use mohp::maimemo::{Card, Current, Progress};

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
