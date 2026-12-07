//! Call history: `~/.local/share/mosaic/calls.json`, newest call first.
//!
//! ```json
//! {"version":1,"calls":[{"number":"+5567991234567","direction":"in","missed":true,"start":1796668320,"duration":0}]}
//! ```

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::number::is_same_number;
use crate::storage;

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    In,
    Out,
}

/// How an entry looks in the list: the arrow, and the accent for missed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CallKind {
    In,
    Out,
    Missed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallRecord {
    pub number: String,
    pub direction: Direction,
    #[serde(default)]
    pub missed: bool,
    /// Unix seconds when the call started ringing or dialing.
    pub start: i64,
    /// Seconds talking (0 if never answered).
    #[serde(default)]
    pub duration: i64,
}

impl CallRecord {
    pub fn kind(&self) -> CallKind {
        match (self.missed, self.direction) {
            (true, _) => CallKind::Missed,
            (false, Direction::In) => CallKind::In,
            (false, Direction::Out) => CallKind::Out,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct CallLog {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    calls: Vec<CallRecord>,
}

/// Consecutive calls with the same number and kind, shown as one entry
/// ("Ana (3)"). `members` are indices into the newest-first list.
#[derive(Debug, Clone, PartialEq)]
pub struct CallGroup {
    pub number: String,
    pub kind: CallKind,
    pub start: i64,
    pub members: Vec<usize>,
}

/// A missing or broken file reads as an empty history.
pub fn parse_log(text: &str) -> Vec<CallRecord> {
    let mut calls = serde_json::from_str::<CallLog>(text).map(|log| log.calls).unwrap_or_default();
    sort_newest_first(&mut calls);
    calls
}

pub fn serialize_log(calls: &[CallRecord]) -> String {
    let log = CallLog { version: VERSION, calls: calls.to_vec() };
    serde_json::to_string_pretty(&log).unwrap_or_default()
}

pub fn sort_newest_first(calls: &mut [CallRecord]) {
    calls.sort_by(|a, b| b.start.cmp(&a.start));
}

pub fn group_calls(calls: &[CallRecord]) -> Vec<CallGroup> {
    let mut groups: Vec<CallGroup> = Vec::new();
    for (index, call) in calls.iter().enumerate() {
        let joining = groups.last_mut().filter(|g| g.kind == call.kind() && is_same_number(&g.number, &call.number));
        match joining {
            Some(group) => group.members.push(index),
            None => groups.push(CallGroup {
                number: call.number.clone(),
                kind: call.kind(),
                start: call.start,
                members: vec![index],
            }),
        }
    }
    groups
}

/// Drops the given indices (of the newest-first list).
pub fn remove_indices(calls: &mut Vec<CallRecord>, indices: &[usize]) {
    let mut index = 0;
    calls.retain(|_| {
        let keep = !indices.contains(&index);
        index += 1;
        keep
    });
}

// ---------------------------------------------------------------------------
// The file

/// The history on disk. In demo mode it starts with made-up calls and is
/// never written.
#[derive(Default)]
pub struct CallStore {
    pub calls: Vec<CallRecord>,
    path: PathBuf,
    demo: bool,
}

impl CallStore {
    pub fn open(demo: bool) -> Self {
        let path = storage::data_dir().join("calls.json");
        let mut calls = match demo {
            true => crate::demo::history(clock::now()),
            false => fs::read_to_string(&path).map(|text| parse_log(&text)).unwrap_or_default(),
        };
        sort_newest_first(&mut calls);
        Self { calls, path, demo }
    }

    pub fn add(&mut self, records: Vec<CallRecord>) {
        if records.is_empty() {
            return;
        }
        self.calls.extend(records);
        sort_newest_first(&mut self.calls);
        self.save();
    }

    /// Deletes one entry of the list as shown (a group of calls).
    pub fn remove_group(&mut self, index: usize) {
        let Some(group) = group_calls(&self.calls).into_iter().nth(index) else { return };
        remove_indices(&mut self.calls, &group.members);
        self.save();
    }

    pub fn clear(&mut self) {
        self.calls.clear();
        self.save();
    }

    fn save(&self) {
        if self.demo {
            return;
        }
        storage::write_atomically(&self.path, &serialize_log(&self.calls));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(number: &str, direction: Direction, missed: bool, start: i64, duration: i64) -> CallRecord {
        CallRecord { number: number.into(), direction, missed, start, duration }
    }

    #[test]
    fn kind_comes_from_direction_and_missed() {
        assert_eq!(record("1", Direction::In, false, 0, 9).kind(), CallKind::In);
        assert_eq!(record("1", Direction::Out, false, 0, 9).kind(), CallKind::Out);
        assert_eq!(record("1", Direction::In, true, 0, 0).kind(), CallKind::Missed);
    }

    #[test]
    fn parses_the_file_newest_first() {
        let text = r#"{"version":1,"calls":[
            {"number":"+5567991234567","direction":"out","missed":false,"start":100,"duration":42},
            {"number":"190","direction":"in","missed":true,"start":300,"duration":0}
        ]}"#;
        assert_eq!(
            parse_log(text),
            vec![record("190", Direction::In, true, 300, 0), record("+5567991234567", Direction::Out, false, 100, 42)]
        );
    }

    #[test]
    fn missing_optional_fields_and_unknown_ones_are_fine() {
        let text = r#"{"version":1,"calls":[{"number":"190","direction":"in","start":5,"extra":true}]}"#;
        assert_eq!(parse_log(text), vec![record("190", Direction::In, false, 5, 0)]);
    }

    #[test]
    fn a_broken_file_reads_as_empty() {
        assert!(parse_log("").is_empty());
        assert!(parse_log("{").is_empty());
        assert!(parse_log(r#"{"version":1,"calls":[{"number":1}]}"#).is_empty());
    }

    #[test]
    fn serializes_with_version_and_round_trips() {
        let calls = vec![record("190", Direction::In, true, 300, 0)];
        let text = serialize_log(&calls);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["calls"][0]["direction"], "in");
        assert_eq!(value["calls"][0]["missed"], true);
        assert_eq!(parse_log(&text), calls);
    }

    #[test]
    fn sorts_newest_first() {
        let mut calls = vec![record("a", Direction::In, false, 1, 0), record("b", Direction::In, false, 9, 0)];
        sort_newest_first(&mut calls);
        assert_eq!(calls[0].number, "b");
    }

    #[test]
    fn groups_consecutive_calls_with_the_same_number_and_kind() {
        let calls = vec![
            record("+55 67 99123-4567", Direction::In, true, 50, 0),
            record("67991234567", Direction::In, true, 40, 0),
            record("+5567991234567", Direction::Out, false, 30, 12),
            record("190", Direction::Out, false, 20, 60),
            record("+5567991234567", Direction::Out, false, 10, 5),
        ];
        let groups = group_calls(&calls);
        assert_eq!(groups.len(), 4);
        assert_eq!(groups[0].members, vec![0, 1]);
        assert_eq!(groups[0].kind, CallKind::Missed);
        assert_eq!(groups[0].start, 50);
        assert_eq!(groups[0].number, "+55 67 99123-4567");
        assert_eq!(groups[1].members, vec![2]);
        assert_eq!(groups[2].members, vec![3]);
        assert_eq!(groups[3].members, vec![4]);
    }

    #[test]
    fn no_calls_no_groups() {
        assert!(group_calls(&[]).is_empty());
    }

    #[test]
    fn removes_a_group() {
        let mut calls = vec![
            record("a", Direction::In, false, 3, 0),
            record("b", Direction::In, false, 2, 0),
            record("c", Direction::In, false, 1, 0),
        ];
        remove_indices(&mut calls, &[0, 2]);
        assert_eq!(calls, vec![record("b", Direction::In, false, 2, 0)]);
        remove_indices(&mut calls, &[7]);
        assert_eq!(calls.len(), 1);
    }
}
