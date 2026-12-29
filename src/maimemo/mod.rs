mod client;
mod protocol;

use std::time::Duration;
use thiserror::Error;

pub use client::{Study, StudyEvent, check_session};

pub const LOGIN_URL: &str = "https://tc-apis.maimemo.com/study/api/v1/users/auth/cli";

#[derive(Clone, PartialEq, Eq)]
pub struct Sid(String);

impl Sid {
    pub fn parse(value: &str) -> Result<Self, StudyError> {
        let value = value.trim();
        let value = value.strip_prefix("sid=").unwrap_or(value);
        if value.is_empty()
            || value.len() > 4096
            || !value
                .bytes()
                .all(|c| c.is_ascii_graphic() && !b"\",;\\".contains(&c))
        {
            return Err(StudyError::BadSid);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StudyError {
    #[error("请粘贴登录页面提供的完整 SID")]
    BadSid,
    #[error("SID 无效或已过期，请重新登录")]
    Unauthorized,
    #[error("墨墨未授予学习权限，请检查自动同步和网页版资格")]
    Forbidden,
    #[error("墨墨服务端关闭了学习连接")]
    Closed,
    #[error("暂时无法连接墨墨，请检查网络")]
    Offline,
    #[error("墨墨服务响应超时")]
    Timeout,
    #[error("墨墨服务返回了无法识别的数据，请检查客户端版本")]
    Protocol,
    #[error("学习进度已在其他设备更改")]
    Changed,
    #[error("墨墨未接受请求，请检查学习状态和自动同步设置")]
    Rejected,
    #[error("请求过于频繁，请稍后再试")]
    RateLimited,
}

impl StudyError {
    pub fn connection_lost(self) -> bool {
        matches!(self, Self::Closed | Self::Offline | Self::Timeout)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub finished: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub spelling: String,
    pub phonetic: String,
    pub definition: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Current {
    pub card: Option<Card>,
    pub progress: Option<Progress>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Rating {
    Familiar = 1,
    Vague = 2,
    Forget = 3,
}

impl Rating {
    pub fn label(self) -> &'static str {
        match self {
            Self::Familiar => "认识",
            Self::Vague => "模糊",
            Self::Forget => "忘记",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub rating: Rating,
    pub recall: Duration,
    pub study: Duration,
}
