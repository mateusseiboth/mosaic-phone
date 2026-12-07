//! Follows each call from the first time the modem lists it until it ends,
//! and turns it into a history record: when it started, whether it was
//! answered and for how long.

use std::collections::{HashMap, HashSet};

use crate::history::{CallRecord, Direction};
use crate::modem::{CallSnapshot, CallState};

struct Tracked {
    number: String,
    direction: Direction,
    start: i64,
    answered_at: Option<i64>,
}

impl Tracked {
    fn finish(self, now: i64) -> CallRecord {
        CallRecord {
            missed: self.direction == Direction::In && self.answered_at.is_none(),
            duration: self.answered_at.map_or(0, |answered| now - answered),
            number: self.number,
            direction: self.direction,
            start: self.start,
        }
    }
}

#[derive(Default)]
pub struct CallTracker {
    calls: HashMap<String, Tracked>,
    /// Ended calls the modem still lists (until they're deleted), so they
    /// aren't recorded twice.
    finished: HashSet<String>,
}

impl CallTracker {
    /// Feeds what the modem lists now; returns the calls that just ended.
    pub fn observe(&mut self, calls: &[CallSnapshot], now: i64) -> Vec<CallRecord> {
        self.finished.retain(|path| calls.iter().any(|c| &c.path == path));
        for call in calls {
            if self.finished.contains(&call.path) {
                continue;
            }
            self.update(call, now);
        }
        let ended: Vec<String> = self.calls.keys().filter(|path| is_over(calls, path)).cloned().collect();
        ended.into_iter().filter_map(|path| self.finish(path, now)).collect()
    }

    /// When the call at `path` was answered (for the duration on screen).
    pub fn answered_at(&self, path: &str) -> Option<i64> {
        self.calls.get(path).and_then(|t| t.answered_at)
    }

    fn update(&mut self, call: &CallSnapshot, now: i64) {
        let tracked = self.calls.entry(call.path.clone()).or_insert_with(|| Tracked {
            number: String::new(),
            direction: call.direction,
            start: now,
            answered_at: None,
        });
        if !call.number.is_empty() {
            tracked.number = call.number.clone();
        }
        if call.state == CallState::Active && tracked.answered_at.is_none() {
            tracked.answered_at = Some(now);
        }
    }

    fn finish(&mut self, path: String, now: i64) -> Option<CallRecord> {
        let tracked = self.calls.remove(&path)?;
        self.finished.insert(path);
        Some(tracked.finish(now))
    }
}

/// Ended, or no longer listed at all.
fn is_over(calls: &[CallSnapshot], path: &str) -> bool {
    calls.iter().find(|c| c.path == path).is_none_or(|c| c.state == CallState::Terminated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(path: &str, direction: Direction, state: CallState) -> CallSnapshot {
        CallSnapshot { path: path.into(), number: "+5567991234567".into(), direction, state }
    }

    #[test]
    fn an_answered_outgoing_call_records_its_talk_time() {
        let mut tracker = CallTracker::default();
        assert!(tracker.observe(&[snap("/c/1", Direction::Out, CallState::Dialing)], 100).is_empty());
        assert!(tracker.observe(&[snap("/c/1", Direction::Out, CallState::Active)], 110).is_empty());
        assert_eq!(tracker.answered_at("/c/1"), Some(110));
        assert!(tracker.observe(&[snap("/c/1", Direction::Out, CallState::Active)], 150).is_empty());
        let ended = tracker.observe(&[snap("/c/1", Direction::Out, CallState::Terminated)], 170);
        assert_eq!(
            ended,
            vec![CallRecord {
                number: "+5567991234567".into(),
                direction: Direction::Out,
                missed: false,
                start: 100,
                duration: 60
            }]
        );
        assert_eq!(tracker.answered_at("/c/1"), None);
    }

    #[test]
    fn an_incoming_call_never_answered_is_missed() {
        let mut tracker = CallTracker::default();
        tracker.observe(&[snap("/c/2", Direction::In, CallState::RingingIn)], 200);
        // Gone from the list without a Terminated state (deleted elsewhere).
        let ended = tracker.observe(&[], 215);
        assert_eq!(ended.len(), 1);
        assert!(ended[0].missed);
        assert_eq!(ended[0].start, 200);
        assert_eq!(ended[0].duration, 0);
    }

    #[test]
    fn an_answered_incoming_call_is_not_missed() {
        let mut tracker = CallTracker::default();
        tracker.observe(&[snap("/c/3", Direction::In, CallState::RingingIn)], 300);
        tracker.observe(&[snap("/c/3", Direction::In, CallState::Active)], 305);
        let ended = tracker.observe(&[snap("/c/3", Direction::In, CallState::Terminated)], 365);
        assert!(!ended[0].missed);
        assert_eq!(ended[0].duration, 60);
    }

    #[test]
    fn an_unanswered_outgoing_call_is_not_missed() {
        let mut tracker = CallTracker::default();
        tracker.observe(&[snap("/c/4", Direction::Out, CallState::RingingOut)], 400);
        let ended = tracker.observe(&[snap("/c/4", Direction::Out, CallState::Terminated)], 420);
        assert!(!ended[0].missed);
        assert_eq!(ended[0].duration, 0);
    }

    #[test]
    fn a_call_is_recorded_once() {
        let mut tracker = CallTracker::default();
        tracker.observe(&[snap("/c/5", Direction::In, CallState::RingingIn)], 500);
        assert_eq!(tracker.observe(&[snap("/c/5", Direction::In, CallState::Terminated)], 510).len(), 1);
        assert!(tracker.observe(&[snap("/c/5", Direction::In, CallState::Terminated)], 511).is_empty());
        assert!(tracker.observe(&[], 512).is_empty());
    }

    #[test]
    fn a_number_learned_later_is_kept() {
        let mut tracker = CallTracker::default();
        let mut first = snap("/c/6", Direction::In, CallState::RingingIn);
        first.number = String::new();
        tracker.observe(&[first], 600);
        tracker.observe(&[snap("/c/6", Direction::In, CallState::RingingIn)], 601);
        let mut last = snap("/c/6", Direction::In, CallState::Terminated);
        last.number = String::new();
        let ended = tracker.observe(&[last], 602);
        assert_eq!(ended[0].number, "+5567991234567");
    }

    #[test]
    fn two_calls_at_once() {
        let mut tracker = CallTracker::default();
        tracker.observe(
            &[snap("/c/7", Direction::Out, CallState::Active), snap("/c/8", Direction::In, CallState::Waiting)],
            700,
        );
        let ended = tracker.observe(&[snap("/c/7", Direction::Out, CallState::Active)], 710);
        assert_eq!(ended.len(), 1);
        assert!(ended[0].missed);
        assert_eq!(tracker.answered_at("/c/7"), Some(700));
    }
}
