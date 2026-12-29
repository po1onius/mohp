use crate::event::{Event, Sender};
use mohp::maimemo::{Answer, Card, Current, Progress, Session, Sid};
use tokio::sync::oneshot;
use tracing::{debug, info};

pub async fn study(ticket: u64, sid: Sid, tx: Sender, mut action: oneshot::Receiver<Answer>) {
    let result = tokio::select! {
        open = Session::open(&sid) => open,
        _ = &mut action => return,
    };
    let (mut session, current) = match result {
        Ok(pair) => pair,
        Err(err) => {
            let _ = tx.try_send(Event::Loaded(ticket, Err(err)));
            return;
        }
    };
    let completed = current.card.is_none();
    if tx.try_send(Event::Loaded(ticket, Ok(current))).is_err() || completed {
        session.close().await;
        return;
    }
    tokio::select! {
        biased;
        problem = session.wait_for_change() => {
            let _ = tx.try_send(Event::Lost(ticket, problem));
            session.close().await;
        }
        answer = action => match answer {
            Ok(answer) => {
                info!(反馈 = answer.rating.label(), 回忆毫秒 = answer.recall.as_millis() as u64,
                      学习毫秒 = answer.study.as_millis() as u64, "正在提交本次反馈");
                let result = session.submit(answer).await;
                let _ = tx.try_send(Event::Submitted(ticket, result));
            }
            Err(_) => {
                debug!("本次未选择反馈，断开学习连接");
                session.close().await;
            }
        }
    }
}

pub fn preview() -> Current {
    Current {
        card: Some(Card {
            id: String::new(),
            spelling: "serendipity".into(),
            phonetic: "ˌserənˈdɪpəti".into(),
            definition: "n. 偶然发现美好事物的能力；意外的惊喜".into(),
        }),
        progress: Some(Progress {
            finished: 12,
            total: 50,
        }),
    }
}
