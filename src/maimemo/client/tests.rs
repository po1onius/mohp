use super::*;
use crate::maimemo::{
    Progress, Rating,
    protocol::{Counts, Interpretation, Vocabulary},
};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

type Peer = WebSocketStream<TcpStream>;

fn sid() -> Sid {
    Sid::parse("sid=test-only").unwrap()
}

async fn recv(peer: &mut Peer) -> Envelope {
    let data = timeout(Duration::from_secs(2), peer.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_data();
    Envelope::decode(data).unwrap()
}

async fn send(peer: &mut Peer, message: Envelope) {
    peer.send(Frame::Binary(message.encode_to_vec().into()))
        .await
        .unwrap();
}

async fn respond(peer: &mut Peer, req: Envelope, data: impl Message) {
    send(
        peer,
        Envelope {
            reply_to: req.id,
            event: req.event,
            success: true,
            data: Some(data.encode_to_vec()),
            ..Default::default()
        },
    )
    .await;
}

async fn mock_server<F: Future<Output = ()> + Send + 'static>(
    action: impl FnOnce(Peer) -> F + Send + 'static,
) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/study/ws/webstudy", listener.local_addr().unwrap());
    let handle = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut peer =
            tokio_tungstenite::accept_hdr_async(stream, |req: &Request, response: Response| {
                assert_eq!(req.headers()[COOKIE], "sid=test-only");
                assert_eq!(req.uri(), "/study/ws/webstudy");
                Ok(response)
            })
            .await
            .unwrap();
        send(&mut peer, Envelope::request("hi", protocol::READY, vec![])).await;
        let init = recv(&mut peer).await;
        assert_eq!(init.event, protocol::INIT);
        send(&mut peer, Envelope::request("beat", protocol::PING, vec![])).await;
        assert_eq!(recv(&mut peer).await, Envelope::pong("beat".into()));
        respond(
            &mut peer,
            init,
            Init {
                ok: Some(true),
                ..Default::default()
            },
        )
        .await;
        let get = recv(&mut peer).await;
        assert_eq!(get.event, protocol::GET_WORD);
        assert_eq!(get.data.as_deref(), Some(&[][..]));
        respond(
            &mut peer,
            get,
            WordResponse {
                word: Some(Vocabulary {
                    id: "remote".into(),
                    spelling: "example".into(),
                    uk: "ɛɡ".into(),
                    ..Default::default()
                }),
                interpretations: vec![Interpretation {
                    text: "例子".into(),
                }],
                progress: Some(Counts {
                    finished: 1,
                    total: 2,
                }),
            },
        )
        .await;
        action(peer).await;
    });
    (url, handle)
}

#[tokio::test]
async fn server_acknowledgement_drives_progress() {
    let (url, server) = mock_server(|mut peer| async move {
        let submit = recv(&mut peer).await;
        assert_eq!(submit.event, protocol::SUBMIT);
        let payload = Submission::decode(submit.data.as_deref().unwrap()).unwrap();
        assert_eq!(payload.id, "remote");
        assert_eq!(payload.rating, 2);
        assert_eq!(payload.recall_ms, 523);
        assert_eq!(payload.study_ms, 807);
        respond(
            &mut peer,
            submit,
            Receipt {
                next: Some(WordResponse {
                    progress: Some(Counts {
                        finished: 2,
                        total: 2,
                    }),
                    ..Default::default()
                }),
            },
        )
        .await;
    })
    .await;
    let (session, current) = Session::open_at(&sid(), &url).await.unwrap();
    let card = current.card.unwrap();
    assert_eq!(card.spelling, "example");
    assert_eq!(card.definition, "例子");
    let next = session
        .submit(Answer {
            rating: Rating::Vague,
            recall: Duration::from_millis(523),
            study: Duration::from_millis(807),
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        next.progress,
        Some(Progress {
            finished: 2,
            total: 2
        })
    );
    assert!(next.card.is_none());
    server.await.unwrap();
}

#[tokio::test]
async fn revision_invalidates_card_and_close_never_rates_it() {
    let (url, server) = mock_server(|mut peer| async move {
        send(
            &mut peer,
            Envelope::request("new", protocol::REVISION, vec![]),
        )
        .await;
        assert!(matches!(peer.next().await, Some(Ok(Frame::Close(_)))));
    })
    .await;
    let (mut session, _) = Session::open_at(&sid(), &url).await.unwrap();
    assert_eq!(session.wait_for_change().await, StudyError::Changed);
    session.close().await;
    server.await.unwrap();
}

#[tokio::test]
async fn missing_ack_is_not_a_success() {
    let (url, server) = mock_server(|mut peer| async move {
        let submit = recv(&mut peer).await;
        assert_eq!(submit.event, protocol::SUBMIT);
        peer.close(None).await.unwrap();
    })
    .await;
    let (session, _) = Session::open_at(&sid(), &url).await.unwrap();
    let result = session
        .submit(Answer {
            rating: Rating::Forget,
            recall: Duration::ZERO,
            study: Duration::ZERO,
        })
        .await;
    assert_eq!(result, Err(StudyError::Closed));
    server.await.unwrap();
}

#[test]
fn bad_credentials_never_enter_a_header() {
    for invalid in ["", "sid=", "x\r\nFoo: bar", "x; y=z", "SID 不合法", "a b"] {
        assert!(Sid::parse(invalid).is_err());
    }
    assert!(cookie(&sid()).unwrap().is_sensitive());
    assert!(!format!("{:?}", cookie(&sid())).contains("test-only"));
}

async fn precheck_server(status: &str, body: &str) -> (String, tokio::task::JoinHandle<()>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/precheck", listener.local_addr().unwrap());
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut raw = Vec::new();
        while !raw.ends_with(b"\r\n\r\n{}") {
            let n = stream.read_buf(&mut raw).await.unwrap();
            assert!(n > 0 && raw.len() < 8192);
        }
        let headers = String::from_utf8(raw).unwrap().to_ascii_lowercase();
        assert!(headers.starts_with("post /precheck http/1.1"));
        assert!(headers.contains("\r\ncookie: sid=test-only\r\n"));
        stream.write_all(response.as_bytes()).await.unwrap();
    });
    (endpoint, server)
}

async fn precheck(status: &str, body: &str) -> Result<(), StudyError> {
    let (endpoint, server) = precheck_server(status, body).await;
    let result = check_at(&sid(), &endpoint).await;
    server.await.unwrap();
    result
}

const ALLOWED: &str = r#"{"success":true,"errors":[],"data":{"is_privileged":true}}"#;
const DENIED: &str = r#"{"success":true,"errors":[],"data":{"is_privileged":false}}"#;

#[tokio::test]
async fn precheck_requires_a_successful_result_and_explicit_learning_access() {
    assert_eq!(precheck("200 OK", ALLOWED).await, Ok(()));
    assert_eq!(precheck("200 OK", DENIED).await, Err(StudyError::Forbidden));
    for invalid in [
        r#"{"success":false,"errors":[],"data":{"is_privileged":true}}"#,
        r#"{"success":true,"errors":[{"code":"ERROR"}],"data":{"is_privileged":true}}"#,
    ] {
        assert_eq!(precheck("200 OK", invalid).await, Err(StudyError::Rejected));
    }
    for invalid in [
        r#"{"is_privileged":false}"#,
        r#"{"success":true,"data":{}}"#,
        r#"{"success":true,"data":null}"#,
        r#"{}"#,
    ] {
        assert_eq!(precheck("200 OK", invalid).await, Err(StudyError::Protocol));
    }
}

#[tokio::test]
async fn precheck_distinguishes_http_failures_from_malformed_responses() {
    assert_eq!(
        precheck("401 Unauthorized", "login again").await,
        Err(StudyError::Unauthorized)
    );
    assert_eq!(
        precheck("429 Too Many Requests", "").await,
        Err(StudyError::RateLimited)
    );
    assert_eq!(
        precheck("200 OK", "<html>").await,
        Err(StudyError::Protocol)
    );
}

#[tokio::test]
async fn no_learning_connection_is_attempted_after_denied_precheck() {
    let (http, server) = precheck_server("200 OK", DENIED).await;
    assert_eq!(
        verify_at(&sid(), &http, "invalid endpoint").await,
        Err(StudyError::Forbidden)
    );
    server.await.unwrap();
}

#[tokio::test]
async fn connection_test_reads_current_word_and_closes_without_feedback() {
    let (http, precheck) = precheck_server("200 OK", ALLOWED).await;
    let (ws, study) = mock_server(|mut peer| async move {
        assert!(matches!(peer.next().await, Some(Ok(Frame::Close(_)))));
    })
    .await;
    assert_eq!(verify_at(&sid(), &http, &ws).await, Ok(()));
    precheck.await.unwrap();
    study.await.unwrap();
}

#[tokio::test]
async fn server_can_deny_access_after_successful_http_and_websocket_handshakes() {
    use tungstenite::protocol::{CloseFrame, frame::coding::CloseCode};
    let (http, precheck) = precheck_server("200 OK", ALLOWED).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/study/ws/webstudy", listener.local_addr().unwrap());
    let study = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut peer = tokio_tungstenite::accept_async(socket).await.unwrap();
        peer.close(Some(CloseFrame {
            code: CloseCode::from(3400),
            reason: "permission denied".into(),
        }))
        .await
        .unwrap();
    });
    assert_eq!(
        verify_at(&sid(), &http, &url).await,
        Err(StudyError::Forbidden)
    );
    precheck.await.unwrap();
    study.await.unwrap();
}
