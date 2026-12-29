use super::protocol::{self, Envelope, Init, Receipt, Submission, WordResponse};
use super::{Answer, Current, Sid, StudyError};
use futures_util::{SinkExt, StreamExt};
use prost::Message;
use reqwest::header::{COOKIE, HeaderValue, USER_AGENT};
use std::time::Duration;
use tokio::{
    net::TcpStream,
    time::{Instant, timeout, timeout_at},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{self, Message as Frame, client::IntoClientRequest, protocol::WebSocketConfig},
};
use tracing::{debug, info, warn};

const PRECHECK: &str = "https://tc-apis.maimemo.com/study/api/v1/webstudy/precheck";
const STUDY: &str = "wss://tc-apis.maimemo.com/study/ws/webstudy";
const WAIT: Duration = Duration::from_secs(12);
const KEEP_ALIVE: Duration = Duration::from_secs(45);
const MAX_BYTES: usize = 4 * 1024 * 1024;
const AGENT: &str = concat!(
    "MOHP/",
    env!("CARGO_PKG_VERSION"),
    " (MemoCli/1.2.1 compatible)"
);

fn cookie(sid: &Sid) -> Result<HeaderValue, StudyError> {
    let mut header =
        HeaderValue::from_str(&format!("sid={}", sid.expose())).map_err(|_| StudyError::BadSid)?;
    header.set_sensitive(true);
    Ok(header)
}

fn status_error(status: u16) -> StudyError {
    match status {
        401 => StudyError::Unauthorized,
        403 => StudyError::Forbidden,
        429 => StudyError::RateLimited,
        500..=599 => StudyError::Offline,
        _ => StudyError::Rejected,
    }
}

fn socket_error(err: tungstenite::Error) -> StudyError {
    match err {
        tungstenite::Error::Http(res) => status_error(res.status().as_u16()),
        tungstenite::Error::Capacity(_) | tungstenite::Error::Utf8(_) => StudyError::Protocol,
        _ => StudyError::Offline,
    }
}

pub async fn check_session(sid: &Sid) -> Result<(), StudyError> {
    verify_at(sid, PRECHECK, STUDY).await
}

async fn verify_at(sid: &Sid, precheck: &str, study: &str) -> Result<(), StudyError> {
    check_at(sid, precheck).await?;
    let session = Session::open_at(sid, study).await?;
    session.close().await;
    info!("墨墨学习连接测试通过，未提交反馈");
    Ok(())
}

#[derive(serde::Deserialize)]
struct Precheck {
    success: bool,
    errors: Option<Vec<serde::de::IgnoredAny>>,
    data: Option<Permissions>,
}

#[derive(serde::Deserialize)]
struct Permissions {
    is_privileged: Option<bool>,
}

async fn check_at(sid: &Sid, endpoint: &str) -> Result<(), StudyError> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(WAIT)
        .build()
        .map_err(|_| StudyError::Offline)?;
    let response = client
        .post(endpoint)
        .header(USER_AGENT, AGENT)
        .header(COOKIE, cookie(sid)?)
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .map_err(|err| {
            if err.is_timeout() {
                StudyError::Timeout
            } else {
                StudyError::Offline
            }
        })?;
    if !response.status().is_success() {
        return Err(status_error(response.status().as_u16()));
    }
    let result = response
        .json::<Precheck>()
        .await
        .map_err(|_| StudyError::Protocol)?;
    if !result.success || result.errors.is_some_and(|errors| !errors.is_empty()) {
        return Err(StudyError::Rejected);
    }
    match result.data.and_then(|data| data.is_privileged) {
        Some(true) => {
            debug!("墨墨学习权限预检通过，正在验证学习连接");
            Ok(())
        }
        Some(false) => {
            warn!("登录预检成功，但墨墨未授予网页学习权限");
            Err(StudyError::Forbidden)
        }
        None => Err(StudyError::Protocol),
    }
}

struct Session {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    current: Option<Current>,
    american: bool,
    revision: bool,
    last_received: Instant,
    probe_deadline: Option<Instant>,
}

impl Session {
    async fn open_at(sid: &Sid, endpoint: &str) -> Result<Self, StudyError> {
        timeout(WAIT, Self::initialize(sid, endpoint))
            .await
            .map_err(|_| StudyError::Timeout)?
    }

    async fn initialize(sid: &Sid, endpoint: &str) -> Result<Self, StudyError> {
        let mut request = endpoint
            .into_client_request()
            .map_err(|_| StudyError::Protocol)?;
        request.headers_mut().insert(COOKIE, cookie(sid)?);
        request
            .headers_mut()
            .insert(USER_AGENT, HeaderValue::from_static(AGENT));
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_BYTES))
            .max_frame_size(Some(MAX_BYTES));
        let (stream, _) = connect_async_with_config(request, Some(config), true)
            .await
            .map_err(socket_error)?;
        let mut session = Self {
            stream,
            current: None,
            american: false,
            revision: false,
            last_received: Instant::now(),
            probe_deadline: None,
        };
        let ready = session.receive().await?;
        if !ready.errors.is_empty() {
            return Err(ready.error());
        }
        if ready.event != protocol::READY {
            return Err(StudyError::Protocol);
        }
        debug!("墨墨学习连接已就绪");
        let init: Init = session.call(protocol::INIT, vec![]).await?;
        if init.ok == Some(false) {
            return Err(StudyError::Forbidden);
        }
        session.american = init.american();
        session.refresh().await?;
        Ok(session)
    }

    async fn refresh(&mut self) -> Result<(), StudyError> {
        self.current = None;
        let item: WordResponse = timeout(WAIT, self.call(protocol::GET_WORD, vec![]))
            .await
            .map_err(|_| StudyError::Timeout)??;
        let current = item.current(self.american)?;
        info!(进度 = ?current.progress, 有待学词 = current.card.is_some(), "已同步墨墨当前学习状态");
        self.current = Some(current);
        Ok(())
    }

    async fn send(&mut self, envelope: Envelope) -> Result<(), StudyError> {
        self.stream
            .send(Frame::Binary(envelope.encode_to_vec().into()))
            .await
            .map_err(socket_error)
    }

    async fn next_frame(&mut self) -> Result<Option<Frame>, StudyError> {
        let deadline = self
            .probe_deadline
            .unwrap_or(self.last_received + KEEP_ALIVE);
        match timeout_at(deadline, self.stream.next()).await {
            Ok(frame) => frame
                .ok_or(StudyError::Offline)?
                .map(Some)
                .map_err(socket_error),
            Err(_) if self.probe_deadline.is_some() => Err(StudyError::Timeout),
            Err(_) => Ok(None),
        }
    }

    async fn process(&mut self, frame: Option<Frame>) -> Result<Option<Envelope>, StudyError> {
        let Some(frame) = frame else {
            self.probe_deadline = Some(Instant::now() + WAIT);
            self.stream
                .send(Frame::Ping(Default::default()))
                .await
                .map_err(socket_error)?;
            debug!("学习连接长时间无消息，已发送心跳探测");
            return Ok(None);
        };
        self.last_received = Instant::now();
        self.probe_deadline = None;
        match frame {
            Frame::Binary(bytes) => {
                let envelope = Envelope::decode(bytes).map_err(|_| StudyError::Protocol)?;
                if envelope.event == protocol::PING {
                    let id = envelope.id.ok_or(StudyError::Protocol)?;
                    self.send(Envelope::pong(id)).await?;
                } else {
                    return Ok(Some(envelope));
                }
            }
            Frame::Ping(_) => self.stream.flush().await.map_err(socket_error)?,
            Frame::Close(frame) => {
                let code = frame.as_ref().map(|f| u16::from(f.code));
                let denied = frame
                    .as_ref()
                    .is_some_and(|f| f.reason.trim().eq_ignore_ascii_case("permission denied"));
                let error = if denied {
                    StudyError::Forbidden
                } else {
                    StudyError::Closed
                };
                warn!(关闭码 = ?code, 错误 = %error, "墨墨服务端关闭了学习连接");
                return Err(error);
            }
            Frame::Text(_) => return Err(StudyError::Protocol),
            _ => {}
        }

        Ok(None)
    }

    async fn receive(&mut self) -> Result<Envelope, StudyError> {
        loop {
            let frame = self.next_frame().await?;
            if let Some(message) = self.process(frame).await? {
                return Ok(message);
            }
        }
    }

    async fn call<T: Message + Default>(
        &mut self,
        event: i32,
        data: Vec<u8>,
    ) -> Result<T, StudyError> {
        let id = fastrand::f64().to_string();
        self.send(Envelope::request(&id, event, data)).await?;
        loop {
            let message = self.receive().await?;
            if message.event == protocol::REVISION {
                if event != protocol::SUBMIT {
                    return Err(StudyError::Changed);
                }
                self.revision = true;
                continue;
            }
            if message.reply_to.as_deref() != Some(&id) {
                debug!(事件 = message.event, "忽略与当前请求无关的推送");
                continue;
            }
            if message.event != event {
                return Err(StudyError::Protocol);
            }
            let payload = message.payload()?;
            return T::decode(payload.as_slice()).map_err(|_| StudyError::Protocol);
        }
    }

    async fn submit(&mut self, answer: Answer) -> Result<(), StudyError> {
        let id = self
            .current
            .take()
            .and_then(|state| state.card)
            .ok_or(StudyError::Changed)?
            .id;
        let data = Submission::new(id, answer).encode_to_vec();
        let receipt: Receipt = timeout(WAIT, self.call(protocol::SUBMIT, data))
            .await
            .map_err(|_| StudyError::Timeout)??;
        info!(反馈 = answer.rating.label(), "墨墨已确认学习反馈");
        if std::mem::take(&mut self.revision) {
            info!("提交期间收到进度变更，需重新同步当前词");
        } else {
            self.current = receipt
                .next
                .and_then(|word| word.current(self.american).ok())
                .filter(|next| next.card.is_some() || next.progress.is_some());
        }
        Ok(())
    }

    async fn close(mut self) {
        let _ = timeout(Duration::from_millis(400), self.stream.close(None)).await;
    }
}

mod worker;
pub use worker::{Study, StudyEvent};

#[cfg(test)]
mod tests;
