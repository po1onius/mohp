use gpui::WindowId;
use mohp::{
    config::{Appearance, Settings, Timing},
    maimemo::{Current, Rating, StudyError},
};

pub type Sender = async_channel::Sender<Event>;

pub enum Event {
    Show,
    Preview(Timing, Appearance),
    PreviewAppearance(Appearance),
    TogglePause,
    Settings,
    Saved(Settings),
    Quit,
    Closed(WindowId),
    Loaded(u64, Result<Current, StudyError>),
    Lost(u64, StudyError),
    Hover(u64, bool),
    Reveal(u64),
    Rate(u64, Rating),
    Dismiss(u64),
    Submitted(u64, Result<Option<Current>, StudyError>),
}
