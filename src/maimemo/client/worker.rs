use super::*;
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::sleep_until,
};

#[derive(Debug)]
pub enum StudyEvent {
    Loaded(u64, Result<Current, StudyError>),
    Lost(u64, StudyError),
    Synced(u64, Current),
    Submitted(u64, Result<Option<Current>, StudyError>),
}

enum Command {
    Show(u64),
    Hide(u64),
    Submit(u64, Answer),
}

pub struct Study {
    commands: mpsc::UnboundedSender<Command>,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

impl Study {
    pub fn start(runtime: &Handle, sid: Sid, notify: impl Fn(StudyEvent) + Send + 'static) -> Self {
        Self::start_at(runtime, sid, STUDY.to_owned(), notify)
    }

    pub(super) fn start_at(
        runtime: &Handle,
        sid: Sid,
        endpoint: String,
        notify: impl Fn(StudyEvent) + Send + 'static,
    ) -> Self {
        let (commands, rx) = mpsc::unbounded_channel();
        let (stop, stopped) = oneshot::channel();
        let worker = Worker {
            sid,
            endpoint,
            notify,
            rx,
            session: None,
            ticket: 0,
            visible: false,
            reconnect: None,
            retried: false,
        };
        Self {
            commands,
            stop,
            task: runtime.spawn(worker.run(stopped)),
        }
    }

    pub fn show(&self, ticket: u64) -> bool {
        self.commands.send(Command::Show(ticket)).is_ok()
    }

    pub fn hide(&self, ticket: u64) {
        let _ = self.commands.send(Command::Hide(ticket));
    }

    pub fn submit(&self, ticket: u64, answer: Answer) -> bool {
        self.commands.send(Command::Submit(ticket, answer)).is_ok()
    }

    pub async fn shutdown(self) {
        drop(self.commands);
        drop(self.stop);
        let _ = self.task.await;
    }
}

struct Worker<F> {
    sid: Sid,
    endpoint: String,
    notify: F,
    rx: mpsc::UnboundedReceiver<Command>,
    session: Option<Session>,
    ticket: u64,
    visible: bool,
    reconnect: Option<Instant>,
    retried: bool,
}

impl Session {
    async fn wait(
        &mut self,
        rx: &mut mpsc::UnboundedReceiver<Command>,
    ) -> Result<Option<Command>, StudyError> {
        loop {
            let frame = tokio::select! {
                biased;
                frame = self.next_frame() => frame?,
                command = rx.recv() => return Ok(command),
            };
            if let Some(push) = timeout(WAIT, self.process(frame))
                .await
                .map_err(|_| StudyError::Timeout)??
            {
                if push.event == protocol::REVISION {
                    self.current = None;
                    return Err(StudyError::Changed);
                }
                debug!(事件 = push.event, "收到学习服务推送");
            }
        }
    }
}

impl<F: Fn(StudyEvent)> Worker<F> {
    fn retry_in_background(&mut self, error: StudyError) {
        if !self.retried && error.connection_lost() {
            self.retried = true;
            self.reconnect = Some(Instant::now() + Duration::from_secs(2));
            debug!("学习连接意外中断，2 秒后尝试后台重连");
        }
    }

    async fn close(&mut self) {
        if let Some(session) = self.session.take() {
            session.close().await;
            debug!("已释放学习连接和缓存");
        }
    }

    async fn current(&mut self) -> Result<Current, StudyError> {
        if let Some(session) = &mut self.session {
            if session.current.is_none() || session.probe_deadline.is_some() {
                session.refresh().await?;
            } else {
                debug!("复用学习会话中的当前词");
            }
        } else {
            self.session = Some(Session::open_at(&self.sid, &self.endpoint).await?);
        }
        self.session
            .as_ref()
            .and_then(|s| s.current.clone())
            .ok_or(StudyError::Protocol)
    }

    async fn load(&mut self, show: bool) {
        self.reconnect = None;
        let result = self.current().await;
        let done = result.as_ref().is_ok_and(|state| state.card.is_none());
        self.visible = show && result.is_ok() && !done;
        let release = done || result.is_err();
        let event = match (show, result) {
            (true, result) => StudyEvent::Loaded(self.ticket, result),
            (false, Ok(state)) => StudyEvent::Synced(self.ticket, state),
            (false, Err(error)) => {
                self.retry_in_background(error);
                StudyEvent::Lost(self.ticket, error)
            }
        };
        (self.notify)(event);
        if release {
            self.close().await;
        }
    }

    async fn submit(&mut self, answer: Answer) {
        self.visible = false;
        let Some(session) = &mut self.session else {
            (self.notify)(StudyEvent::Lost(self.ticket, StudyError::Closed));
            return;
        };
        info!(
            反馈 = answer.rating.label(),
            回忆毫秒 = answer.recall.as_millis() as u64,
            学习毫秒 = answer.study.as_millis() as u64,
            "正在提交本次反馈"
        );
        match session.submit(answer).await {
            Err(err) => {
                (self.notify)(StudyEvent::Submitted(self.ticket, Err(err)));
                self.close().await;
            }
            Ok(()) => {
                (self.notify)(StudyEvent::Submitted(
                    self.ticket,
                    Ok(session.current.clone()),
                ));
                match &session.current {
                    Some(current) if current.card.is_none() => self.close().await,
                    Some(_) => debug!("已保留墨墨返回的下一词"),
                    None => debug!("评分已确认，需补取当前词"),
                }
            }
        }
    }

    async fn next(&mut self) -> Result<Option<Command>, StudyError> {
        loop {
            if let Some(session) = &mut self.session {
                if session.current.is_some() {
                    return session.wait(&mut self.rx).await;
                }
            } else if let Some(at) = self.reconnect {
                tokio::select! {
                    command = self.rx.recv() => return Ok(command),
                    _ = sleep_until(at) => info!("后台重新连接墨墨并同步学习状态"),
                }
            } else {
                return Ok(self.rx.recv().await);
            }
            self.load(false).await;
        }
    }

    async fn run(mut self, mut stopped: oneshot::Receiver<()>) {
        loop {
            let event = tokio::select! {
                biased;
                _ = &mut stopped => break,
                event = self.next() => event,
            };
            match event {
                Ok(None) => break,
                Ok(Some(Command::Show(ticket))) => {
                    self.ticket = ticket;
                    self.retried = false;
                    tokio::select! {
                        biased;
                        _ = &mut stopped => break,
                        _ = self.load(true) => {}
                    }
                }
                Ok(Some(Command::Hide(id))) if self.ticket == id => {
                    self.visible = false;
                    debug!("浮窗已隐藏，保留学习会话");
                }
                Ok(Some(Command::Submit(id, answer))) if self.visible && id == self.ticket => {
                    self.submit(answer).await;
                }
                Ok(Some(_)) => debug!("忽略已失效的浮窗指令"),
                Err(err) => {
                    self.visible = false;
                    (self.notify)(StudyEvent::Lost(self.ticket, err));
                    if err == StudyError::Changed {
                        debug!("当前词已失效，正在同一会话内重新取词");
                    } else {
                        self.close().await;
                        self.retry_in_background(err);
                    }
                }
            }
        }
        self.close().await;
    }
}
