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

async fn accept_word(listener: &TcpListener, word_id: &str) -> Peer {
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
                id: word_id.into(),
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
    peer
}

async fn mock_server<F: Future<Output = ()> + Send + 'static>(
    action: impl FnOnce(Peer) -> F + Send + 'static,
) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/study/ws/webstudy", listener.local_addr().unwrap());
    let handle = tokio::spawn(async move {
        let peer = accept_word(&listener, "remote").await;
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
    let mut session = Session::open_at(&sid(), &url).await.unwrap();
    let card = session.current.as_ref().unwrap().card.as_ref().unwrap();
    assert_eq!(card.spelling, "example");
    assert_eq!(card.definition, "例子");
    session
        .submit(Answer {
            rating: Rating::Vague,
            recall: Duration::from_millis(523),
            study: Duration::from_millis(807),
        })
        .await
        .unwrap();
    let next = session.current.as_ref().unwrap();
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
async fn missing_ack_is_not_a_success() {
    let (url, server) = mock_server(|mut peer| async move {
        let submit = recv(&mut peer).await;
        assert_eq!(submit.event, protocol::SUBMIT);
        peer.close(None).await.unwrap();
    })
    .await;
    let mut session = Session::open_at(&sid(), &url).await.unwrap();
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

type Events = tokio::sync::mpsc::UnboundedReceiver<StudyEvent>;

async fn event(events: &mut Events) -> StudyEvent {
    timeout(Duration::from_secs(3), events.recv())
        .await
        .unwrap()
        .unwrap()
}

async fn loaded(events: &mut Events, ticket: u64, id: &str) {
    let StudyEvent::Loaded(actual, Ok(state)) = event(events).await else {
        panic!("未收到当前词");
    };
    assert_eq!(actual, ticket);
    assert_eq!(state.card.unwrap().id, id);
}

async fn connected() -> (Study, Peer, Events, TcpListener) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/study/ws/webstudy", listener.local_addr().unwrap());
    let (tx, mut events) = tokio::sync::mpsc::unbounded_channel();
    let study = Study::start_at(
        &tokio::runtime::Handle::current(),
        sid(),
        url,
        move |event| {
            let _ = tx.send(event);
        },
    );
    assert!(study.show(1));
    let peer = timeout(Duration::from_secs(3), accept_word(&listener, "first"))
        .await
        .unwrap();
    loaded(&mut events, 1, "first").await;
    (study, peer, events, listener)
}

fn answer() -> Answer {
    Answer {
        rating: Rating::Familiar,
        recall: Duration::from_millis(305),
        study: Duration::from_millis(600),
    }
}

fn word(id: &str) -> WordResponse {
    WordResponse {
        word: Some(Vocabulary {
            id: id.into(),
            spelling: id.into(),
            ..Default::default()
        }),
        ..Default::default()
    }
}

async fn submission(peer: &mut Peer, id: &str) -> Envelope {
    let request = recv(peer).await;
    assert_eq!(request.event, protocol::SUBMIT);
    let payload = Submission::decode(request.data.as_deref().unwrap()).unwrap();
    assert_eq!(payload.id, id);
    request
}

async fn assert_closed(peer: &mut Peer) {
    assert!(matches!(
        timeout(Duration::from_secs(2), peer.next()).await.unwrap(),
        Some(Ok(Frame::Close(_)))
    ));
}

#[tokio::test]
async fn hidden_card_keeps_both_heartbeats_and_uses_the_next_word_without_refetch() {
    let (study, mut peer, mut events, _listener) = connected().await;
    study.hide(1);
    assert!(study.submit(1, answer()));
    send(&mut peer, Envelope::request("idle", protocol::PING, vec![])).await;
    assert_eq!(recv(&mut peer).await, Envelope::pong("idle".into()));
    peer.send(Frame::Ping(vec![7].into())).await.unwrap();
    assert_eq!(
        peer.next().await.unwrap().unwrap(),
        Frame::Pong(vec![7].into())
    );

    assert!(study.show(2));
    loaded(&mut events, 2, "first").await;
    assert!(study.submit(1, answer()));
    assert!(study.submit(2, answer()));
    let request = submission(&mut peer, "first").await;
    respond(
        &mut peer,
        request,
        Receipt {
            next: Some(word("second")),
        },
    )
    .await;
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Submitted(2, Ok(Some(_)))
    ));
    assert!(study.submit(2, answer()));
    assert!(study.show(3));
    loaded(&mut events, 3, "second").await;
    assert!(study.submit(3, answer()));
    let request = submission(&mut peer, "second").await;
    let done = WordResponse {
        progress: Some(Counts {
            finished: 2,
            total: 2,
        }),
        ..Default::default()
    };
    respond(&mut peer, request, Receipt { next: Some(done) }).await;
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Submitted(3, Ok(Some(Current { card: None, .. })))
    ));
    assert_closed(&mut peer).await;
    study.shutdown().await;
}

#[tokio::test]
async fn missing_next_is_fetched_once_after_ack_on_the_same_socket() {
    let (study, mut peer, mut events, _listener) = connected().await;
    assert!(study.submit(1, answer()));
    let request = submission(&mut peer, "first").await;
    respond(&mut peer, request, Receipt::default()).await;
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Submitted(1, Ok(None))
    ));
    let fetch = recv(&mut peer).await;
    assert_eq!(fetch.event, protocol::GET_WORD);
    respond(&mut peer, fetch, word("fallback")).await;
    assert!(matches!(event(&mut events).await, StudyEvent::Synced(1, _)));
    assert!(study.show(2));
    loaded(&mut events, 2, "fallback").await;
    study.shutdown().await;
    assert_closed(&mut peer).await;
}

#[tokio::test]
async fn revision_invalidates_card_and_close_never_rates_it() {
    for hidden in [true, false] {
        let (study, mut peer, mut events, _listener) = connected().await;
        if hidden {
            study.hide(1);
        }
        send(
            &mut peer,
            Envelope::request("revision", protocol::REVISION, vec![]),
        )
        .await;
        assert!(matches!(
            event(&mut events).await,
            StudyEvent::Lost(1, StudyError::Changed)
        ));
        assert!(study.submit(1, answer()));
        let fetch = recv(&mut peer).await;
        assert_eq!(fetch.event, protocol::GET_WORD);
        respond(&mut peer, fetch, word("after-phone")).await;
        assert!(matches!(event(&mut events).await, StudyEvent::Synced(1, _)));
        assert!(study.show(2));
        loaded(&mut events, 2, "after-phone").await;
        study.shutdown().await;
        assert_closed(&mut peer).await;
    }
}

#[tokio::test]
async fn revision_during_submission_keeps_ack_but_discards_stale_next() {
    let (study, mut peer, mut events, _listener) = connected().await;
    assert!(study.submit(1, answer()));
    let request = submission(&mut peer, "first").await;
    send(
        &mut peer,
        Envelope::request("revision", protocol::REVISION, vec![]),
    )
    .await;
    respond(
        &mut peer,
        request,
        Receipt {
            next: Some(word("stale")),
        },
    )
    .await;
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Submitted(1, Ok(None))
    ));
    let fetch = recv(&mut peer).await;
    assert_eq!(fetch.event, protocol::GET_WORD);
    peer.close(None).await.unwrap();
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Lost(1, StudyError::Closed)
    ));
    study.shutdown().await;
}

#[tokio::test]
async fn idle_disconnect_recovers_without_waiting_for_a_window() {
    let (study, mut peer, mut events, listener) = connected().await;
    study.hide(1);
    peer.close(None).await.unwrap();
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Lost(1, StudyError::Closed)
    ));
    let mut new_peer = timeout(Duration::from_secs(5), accept_word(&listener, "new"))
        .await
        .unwrap();
    assert!(matches!(event(&mut events).await, StudyEvent::Synced(1, _)));
    assert!(study.show(2));
    loaded(&mut events, 2, "new").await;
    study.shutdown().await;
    assert_closed(&mut new_peer).await;
}

#[tokio::test]
async fn unknown_submission_outcome_is_never_replayed_on_reconnect() {
    let (study, mut peer, mut events, listener) = connected().await;
    assert!(study.submit(1, answer()));
    submission(&mut peer, "first").await;
    peer.close(None).await.unwrap();
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Submitted(1, Err(StudyError::Closed))
    ));
    assert!(study.show(2));
    let mut second = timeout(Duration::from_secs(3), accept_word(&listener, "synced"))
        .await
        .unwrap();
    loaded(&mut events, 2, "synced").await;
    study.shutdown().await;
    assert_closed(&mut second).await;
}

#[tokio::test]
async fn shutdown_cancels_a_pending_fetch() {
    let (study, mut peer, mut events, _listener) = connected().await;
    study.submit(1, answer());
    let request = submission(&mut peer, "first").await;
    respond(&mut peer, request, Receipt::default()).await;
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Submitted(1, Ok(None))
    ));
    assert_eq!(recv(&mut peer).await.event, protocol::GET_WORD);
    timeout(Duration::from_secs(1), study.shutdown())
        .await
        .unwrap();
    assert_closed(&mut peer).await;
}

#[tokio::test]
async fn heartbeat_probes_silent_peers_and_times_out_only_if_they_stay_silent() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/study/ws/webstudy", listener.local_addr().unwrap());
    let sid = sid();
    let (session, mut peer) = tokio::join!(
        Session::open_at(&sid, &url),
        accept_word(&listener, "first")
    );
    let mut session = session.unwrap();
    for alive in [true, false] {
        session.last_received = Instant::now() - KEEP_ALIVE;
        let frame = session.next_frame().await.unwrap();
        assert!(frame.is_none());
        session.process(frame).await.unwrap();
        assert!(session.probe_deadline.is_some());
        assert!(matches!(
            peer.next().await.unwrap().unwrap(),
            Frame::Ping(_)
        ));
        if alive {
            peer.flush().await.unwrap();
            let pong = session.next_frame().await.unwrap();
            assert!(matches!(pong, Some(Frame::Pong(_))));
            session.process(pong).await.unwrap();
            assert!(session.probe_deadline.is_none());
        } else {
            session.probe_deadline = Some(Instant::now());
            assert_eq!(session.next_frame().await, Err(StudyError::Timeout));
        }
    }
}

#[tokio::test]
async fn shutdown_waits_for_an_inflight_submission_and_skips_prefetch() {
    let (study, mut peer, mut events, _listener) = connected().await;
    assert!(study.submit(1, answer()));
    let request = submission(&mut peer, "first").await;
    let closing = tokio::spawn(study.shutdown());
    tokio::task::yield_now().await;
    assert!(!closing.is_finished());
    respond(&mut peer, request, Receipt::default()).await;
    assert!(matches!(
        event(&mut events).await,
        StudyEvent::Submitted(1, Ok(None))
    ));
    assert_closed(&mut peer).await;
    closing.await.unwrap();
}

#[tokio::test]
async fn dropping_session_releases_idle_socket_and_prevents_further_updates() {
    let (study, mut peer, mut events, _listener) = connected().await;
    study.hide(1);
    drop(study);
    assert_closed(&mut peer).await;
    assert!(
        timeout(Duration::from_secs(1), events.recv())
            .await
            .unwrap()
            .is_none()
    );
}
