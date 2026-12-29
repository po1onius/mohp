use super::{Answer, Card, Current, Progress, StudyError};
use prost::Message;

pub const READY: i32 = 1;
pub const PING: i32 = 2;
pub const INIT: i32 = 1001;
pub const GET_WORD: i32 = 1002;
pub const SUBMIT: i32 = 1003;
pub const REVISION: i32 = 1004;

#[derive(Clone, PartialEq, Message)]
pub struct Envelope {
    #[prost(string, optional, tag = "1")]
    pub id: Option<String>,
    #[prost(string, optional, tag = "2")]
    pub reply_to: Option<String>,
    #[prost(int32, tag = "3")]
    pub event: i32,
    #[prost(bytes, optional, tag = "4")]
    pub data: Option<Vec<u8>>,
    #[prost(bool, tag = "5")]
    pub success: bool,
    #[prost(message, repeated, tag = "6")]
    pub errors: Vec<ServiceError>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ServiceError {
    #[prost(string, tag = "1")]
    pub code: String,
}

impl Envelope {
    pub fn request(id: &str, event: i32, data: Vec<u8>) -> Self {
        Self {
            id: Some(id.into()),
            reply_to: Some(String::new()),
            event,
            data: Some(data),
            success: true,
            errors: vec![],
        }
    }

    pub fn pong(id: String) -> Self {
        Self {
            reply_to: Some(id),
            ..Self::request("", PING, vec![])
        }
    }

    pub fn payload(self) -> Result<Vec<u8>, StudyError> {
        if self.success && self.errors.is_empty() {
            return match self.data {
                Some(data) => Ok(data),
                None if self.event == SUBMIT => Ok(Vec::new()),
                None => Err(StudyError::Protocol),
            };
        }
        Err(self.error())
    }

    pub fn error(&self) -> StudyError {
        match self.errors.first().map(|e| e.code.as_str()) {
            Some("401" | "UNAUTHENTICATED" | "UNAUTHORIZED") => StudyError::Unauthorized,
            Some("403" | "PERMISSION_DENIED") => StudyError::Forbidden,
            Some("429" | "RESOURCE_EXHAUSTED") => StudyError::RateLimited,
            _ => StudyError::Rejected,
        }
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct Init {
    #[prost(bool, optional, tag = "1")]
    pub ok: Option<bool>,
    #[prost(message, repeated, tag = "3")]
    pub settings: Vec<Setting>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Setting {
    #[prost(string, tag = "1")]
    pub code: String,
    #[prost(message, optional, tag = "2")]
    pub value: Option<SettingValue>,
}

#[derive(Clone, PartialEq, Message)]
pub struct SettingValue {
    #[prost(string, tag = "3")]
    pub text: String,
}

impl Init {
    pub fn american(&self) -> bool {
        self.settings.iter().any(|s| {
            s.code == "app.speech.setting.voc.accent"
                && s.value.as_ref().is_some_and(|v| v.text == "US")
        })
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct WordResponse {
    #[prost(message, optional, tag = "1")]
    pub word: Option<Vocabulary>,
    #[prost(message, repeated, tag = "2")]
    pub interpretations: Vec<Interpretation>,
    #[prost(message, optional, tag = "22")]
    pub progress: Option<Counts>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Vocabulary {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "3")]
    pub spelling: String,
    #[prost(string, tag = "4")]
    pub us: String,
    #[prost(string, tag = "5")]
    pub uk: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Interpretation {
    #[prost(string, tag = "3")]
    pub text: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Counts {
    #[prost(int32, tag = "1")]
    pub finished: i32,
    #[prost(int32, tag = "2")]
    pub total: i32,
}

impl WordResponse {
    pub fn current(self, american: bool) -> Result<Current, StudyError> {
        let progress = self
            .progress
            .map(|p| {
                if p.finished < 0 || p.total < 0 {
                    return Err(StudyError::Protocol);
                }
                Ok(Progress {
                    finished: p.finished as u32,
                    total: p.total as u32,
                })
            })
            .transpose()?;
        let Some(word) = self.word else {
            if progress.is_some_and(|p| p.finished < p.total) {
                return Err(StudyError::Changed);
            }
            return Ok(Current {
                card: None,
                progress,
            });
        };
        if word.id.is_empty() || word.spelling.trim().is_empty() {
            return Err(StudyError::Protocol);
        }
        let phonetic = if american {
            [&word.us, &word.uk]
        } else {
            [&word.uk, &word.us]
        }
        .into_iter()
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or_default()
        .to_owned();
        let definition = self
            .interpretations
            .into_iter()
            .find(|i| !i.text.trim().is_empty())
            .map(|i| i.text.trim().to_owned())
            .unwrap_or_default();
        Ok(Current {
            card: Some(Card {
                id: word.id,
                spelling: word.spelling.trim().to_owned(),
                phonetic,
                definition,
            }),
            progress,
        })
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct Submission {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(int32, tag = "2")]
    pub rating: i32,
    #[prost(int32, tag = "3")]
    pub method: i32,
    #[prost(int32, tag = "4")]
    pub recall_ms: i32,
    #[prost(int32, tag = "5")]
    pub study_ms: i32,
}

impl Submission {
    pub fn new(id: String, answer: Answer) -> Self {
        Self {
            id,
            rating: answer.rating as i32,
            method: 0,
            recall_ms: answer.recall.as_millis().min(i32::MAX as u128) as i32,
            study_ms: answer.study.as_millis().min(i32::MAX as u128) as i32,
        }
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct Receipt {
    #[prost(message, optional, tag = "1")]
    pub next: Option<WordResponse>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maimemo::Rating;
    use std::time::Duration;

    fn fixture(text: &str) -> Vec<u8> {
        text.as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|x| u8::from_str_radix(std::str::from_utf8(x).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn requests_match_memo_cli_1_2_1() {
        for (request, bytes) in [
            (
                Envelope::request("1", INIT, vec![]),
                "0a0131120018e90722002801",
            ),
            (
                Envelope::request("2", GET_WORD, vec![]),
                "0a0132120018ea0722002801",
            ),
            (Envelope::pong("42".into()), "0a0012023432180222002801"),
        ] {
            assert_eq!(request.encode_to_vec(), fixture(bytes));
        }
        for (rating, bytes) in [
            (
                Rating::Familiar,
                "0a0133120018eb0722100a06766f632d3432100120b41028a0062801",
            ),
            (
                Rating::Vague,
                "0a0133120018eb0722100a06766f632d3432100220b41028a0062801",
            ),
            (
                Rating::Forget,
                "0a0133120018eb0722100a06766f632d3432100320b41028a0062801",
            ),
        ] {
            let data = Submission::new(
                "voc-42".into(),
                Answer {
                    rating,
                    recall: Duration::from_millis(2100),
                    study: Duration::from_millis(800),
                },
            )
            .encode_to_vec();
            assert_eq!(
                Envelope::request("3", SUBMIT, data).encode_to_vec(),
                fixture(bytes)
            );
        }
    }

    #[test]
    fn reads_memo_cli_1_2_1_frames() {
        let init = fixture(
            "0a0012013118e907222908011a250a1d6170702e7370656563682e73657474696e672e766f632e616363656e7412041a0255532801",
        );
        let word = fixture(
            "0a0012013218ea0722350a180a06766f632d34321a0668616e646c65220255532a02554b12121a106e2e20e69f840a762e20e5a484e79086b20104082a10642801",
        );
        let ok = fixture(
            "0a0012013318eb0722370a350a180a06766f632d34321a0668616e646c65220255532a02554b12121a106e2e20e69f840a762e20e5a484e79086b20104082a10642801",
        );
        let fail = fixture("0a0012013218ea07320e0a0644454e49454412046f6f7073");
        let data = |buf: &[u8]| Envelope::decode(buf).unwrap().payload().unwrap();
        assert!(Init::decode(&*data(&init)).unwrap().american());
        let word = WordResponse::decode(&*data(&word)).unwrap();
        assert_eq!(
            Receipt::decode(&*data(&ok)).unwrap().next.as_ref(),
            Some(&word)
        );
        let current = word.clone().current(true).unwrap();
        assert_eq!(
            current.progress,
            Some(Progress {
                finished: 42,
                total: 100
            })
        );
        let card = current.card.unwrap();
        assert_eq!(card.spelling, "handle");
        assert_eq!(card.phonetic, "US");
        assert_eq!(card.definition, "n. 柄\nv. 处理");
        assert_eq!(word.current(false).unwrap().card.unwrap().phonetic, "UK");
        assert_eq!(
            Envelope::decode(&*fail).unwrap().payload(),
            Err(StudyError::Rejected)
        );
    }
}
