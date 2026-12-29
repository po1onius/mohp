use gpui::WindowId;
use mohp::{
    config::{Appearance, Settings, Timing},
    maimemo::{Rating, StudyEvent},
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
    Study(StudyEvent),
    Hover(u64, bool),
    Reveal(u64),
    Rate(u64, Rating),
    Dismiss(u64),
}
