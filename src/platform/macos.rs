use core_graphics::{
    display::CGDisplay,
    event::CGEvent,
    event_source::{CGEventSource, CGEventSourceStateID},
};
use gpui::DisplayId;

pub fn active_display() -> Option<DisplayId> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let cursor = CGEvent::new(source).ok()?.location();
    CGDisplay::active_displays()
        .ok()?
        .into_iter()
        .find(|id| {
            let area = CGDisplay::new(*id).bounds();
            cursor.x >= area.origin.x
                && cursor.y >= area.origin.y
                && cursor.x < area.origin.x + area.size.width
                && cursor.y < area.origin.y + area.size.height
        })
        .map(|id| DisplayId::new(id.into()))
}
