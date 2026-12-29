use crate::{
    config::Timing,
    maimemo::{Answer, Rating},
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Idle,
    Loading,
    Visible,
    Submitting,
}

#[derive(Debug, Clone, Copy)]
pub struct Schedule {
    pub timing: Timing,
    phase: Phase,
    ticket: u64,
    next_at: Instant,
    visible_at: Instant,
    revealed_at: Option<Instant>,
    hide_at: Option<Instant>,
}

impl Schedule {
    pub fn new(timing: Timing, now: Instant) -> Self {
        Self {
            timing,
            phase: Phase::Idle,
            ticket: 0,
            next_at: now,
            visible_at: now,
            revealed_at: None,
            hide_at: None,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn ticket(&self) -> u64 {
        self.ticket
    }

    pub fn deadline(&self, auto_show: bool) -> Option<Instant> {
        match self.phase {
            Phase::Idle if auto_show => Some(self.next_at),
            Phase::Visible => self.hide_at,
            _ => None,
        }
    }

    pub fn matches(&self, ticket: u64, phase: Phase) -> bool {
        self.phase == phase && self.ticket == ticket
    }

    pub fn begin(&mut self) -> Option<u64> {
        if self.phase != Phase::Idle {
            return None;
        }
        self.phase = Phase::Loading;
        self.ticket += 1;
        Some(self.ticket)
    }

    pub fn shown(&mut self, ticket: u64, now: Instant) -> bool {
        if !self.matches(ticket, Phase::Loading) {
            return false;
        }
        self.phase = Phase::Visible;
        self.visible_at = now;
        self.hide_at = Some(now + self.timing.hide());
        self.revealed_at = None;
        true
    }

    pub fn hover(&mut self, ticket: u64, inside: bool, now: Instant) {
        if !self.matches(ticket, Phase::Visible) {
            return;
        }
        if inside {
            self.hide_at = None;
        } else if self.hide_at.is_none() {
            self.hide_at = Some(now + self.timing.hide());
        }
    }

    pub fn reveal(&mut self, ticket: u64, now: Instant) {
        if self.matches(ticket, Phase::Visible) {
            self.revealed_at.get_or_insert(now);
        }
    }

    pub fn answer(&mut self, ticket: u64, rating: Rating, now: Instant) -> Option<Answer> {
        if !self.matches(ticket, Phase::Visible) {
            return None;
        }
        let reveal = self.revealed_at?;
        self.phase = Phase::Submitting;
        self.next_at = now + self.timing.interval();
        Some(Answer {
            rating,
            recall: reveal.saturating_duration_since(self.visible_at),
            study: now.saturating_duration_since(reveal),
        })
    }

    pub fn acknowledge(&mut self, ticket: u64) -> bool {
        if !self.matches(ticket, Phase::Submitting) {
            return false;
        }
        self.phase = Phase::Idle;
        true
    }

    pub fn dismiss(&mut self, now: Instant) {
        if self.phase != Phase::Submitting {
            self.phase = Phase::Idle;
            self.next_at = now + self.timing.interval();
        }
    }

    pub fn defer(&mut self, now: Instant, delay: Duration) {
        if self.phase == Phase::Idle {
            self.next_at = now + delay;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Schedule, u64, Instant) {
        let now = Instant::now();
        let mut state = Schedule::new(Timing::default(), now);
        let id = state.begin().unwrap();
        assert!(state.shown(id, now));
        (state, id, now)
    }

    fn seconds(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn hover_cancels_deadline_and_leave_restarts_full_timeout() {
        let (mut state, id, now) = fixture();
        assert_eq!(state.deadline(true), Some(now + seconds(10)));
        state.hover(id, true, now + seconds(9));
        assert_eq!(state.deadline(true), None);
        assert_eq!(state.begin(), None);
        state.hover(id, false, now + seconds(140));
        assert_eq!(state.deadline(true), Some(now + seconds(150)));
        state.hover(id, true, now + seconds(149));
        state.hover(id, false, now + seconds(160));
        state.hover(id, false, now + seconds(161));
        assert_eq!(state.deadline(false), Some(now + seconds(170)));
    }

    #[test]
    fn reveal_required_and_click_only_submits_once() {
        let (mut state, id, now) = fixture();
        assert!(state.answer(id, Rating::Familiar, now).is_none());
        state.reveal(id, now + seconds(2));
        state.reveal(id, now + seconds(3));
        let result = state.answer(id, Rating::Forget, now + seconds(5)).unwrap();
        assert_eq!(result.recall, seconds(2));
        assert_eq!(result.study, seconds(3));
        assert!(state.answer(id, Rating::Vague, now + seconds(5)).is_none());
        assert!(state.begin().is_none());
        assert_eq!(state.deadline(true), None);
        state.dismiss(now + seconds(6));
        assert!(state.acknowledge(id));
        assert_eq!(state.deadline(true), Some(now + seconds(125)));
        assert_eq!(state.deadline(false), None);
    }

    #[test]
    fn timeout_clears_reveal_and_ignores_stale_events() {
        let (mut state, id, now) = fixture();
        state.reveal(id, now + seconds(3));
        state.dismiss(now + seconds(10));
        assert_eq!(state.deadline(true), Some(now + seconds(130)));
        let new_id = state.begin().unwrap();
        let next = now + seconds(130);
        assert!(!state.shown(id, next));
        assert!(state.shown(new_id, next));
        state.hover(id, true, next);
        state.reveal(id, next);
        assert!(state.answer(new_id, Rating::Forget, next).is_none());
        assert_eq!(state.deadline(true), Some(next + seconds(10)));
    }
}
