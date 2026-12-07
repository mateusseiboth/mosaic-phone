//! What QML shows, ready to draw: the history entries and the call on
//! screen, with names from the contacts and times already formatted.

use serde::Serialize;

use crate::clock::format_when;
use crate::contacts::ContactMatch;
use crate::history::{CallGroup, CallKind, CallRecord, Direction, group_calls};
use crate::modem::{CallSnapshot, CallState, find_primary};

/// What the screen calls a number that didn't come through.
pub const PRIVATE_NUMBER: &str = "número privado";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HistoryItem {
    /// Position in the full list (what `deleteEntry` takes).
    pub index: usize,
    pub number: String,
    /// "Ana Souza (2)", or the number.
    pub title: String,
    /// "celular, 14:32", or just the time for unknown numbers.
    pub subtitle: String,
    pub kind: CallKind,
    pub count: usize,
    pub has_contact: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CallView {
    pub path: String,
    pub number: String,
    /// Contact name, or the number.
    pub name: String,
    /// Which of the contact's phones ("celular"), or "".
    pub label: String,
    /// file:// URL of the contact picture, or "".
    pub photo: String,
    pub state: CallState,
    pub direction: Direction,
    /// Unix seconds when answered; 0 while not answered.
    pub since: i64,
    /// Other calls going on (held, waiting).
    pub others: usize,
}

pub fn build_history<F>(calls: &[CallRecord], lookup: F, now: i64, offset: i64) -> Vec<HistoryItem>
where
    F: Fn(&str) -> Option<ContactMatch>,
{
    group_calls(calls)
        .into_iter()
        .enumerate()
        .map(|(index, group)| {
            let contact = lookup(&group.number);
            let when = format_when(group.start, now, offset);
            build_item(index, group, contact, &when)
        })
        .collect()
}

fn build_item(index: usize, group: CallGroup, contact: Option<ContactMatch>, when: &str) -> HistoryItem {
    let has_contact = contact.is_some();
    let (name, kind_label) = contact.map(|c| (c.name, c.kind)).unwrap_or_default();
    let count = group.members.len();
    HistoryItem {
        index,
        title: build_title(&display_label(&name, &group.number), count),
        subtitle: build_subtitle(&kind_label, when),
        kind: group.kind,
        count,
        has_contact,
        number: group.number,
    }
}

pub fn build_call_view<F, A>(calls: &[CallSnapshot], lookup: F, answered_at: A) -> Option<CallView>
where
    F: Fn(&str) -> Option<ContactMatch>,
    A: Fn(&str) -> Option<i64>,
{
    let primary = find_primary(calls)?;
    let (name, label, photo) = lookup(&primary.number).map(|c| (c.name, c.kind, c.photo)).unwrap_or_default();
    let live = calls.iter().filter(|c| c.state.is_live()).count();
    Some(CallView {
        path: primary.path.clone(),
        number: primary.number.clone(),
        name: display_label(&name, &primary.number),
        label,
        photo: build_file_url(&photo),
        state: primary.state,
        direction: primary.direction,
        since: answered_at(&primary.path).unwrap_or(0),
        others: live.saturating_sub(1),
    })
}

/// The contact name, else the number, else "número privado".
fn display_label(name: &str, number: &str) -> String {
    [name, number].into_iter().find(|s| !s.is_empty()).unwrap_or(PRIVATE_NUMBER).to_string()
}

pub fn build_title(label: &str, count: usize) -> String {
    match count {
        0 | 1 => label.to_string(),
        n => format!("{label} ({n})"),
    }
}

pub fn build_subtitle(kind_label: &str, when: &str) -> String {
    match kind_label.is_empty() {
        true => when.to_string(),
        false => format!("{kind_label}, {when}"),
    }
}

pub fn build_file_url(path: &str) -> String {
    match path {
        "" => String::new(),
        p if p.starts_with('/') => format!("file://{p}"),
        p => p.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-07 15:00 in UTC-4.
    const NOW: i64 = 1_796_670_000;
    const OFFSET: i64 = -4 * 3600;
    const TODAY_1432: i64 = 1_796_668_320;
    const YESTERDAY: i64 = 1_796_615_940;

    fn ana(number: &str) -> Option<ContactMatch> {
        crate::number::is_same_number(number, "+5567991234567").then(|| ContactMatch {
            name: "Ana Souza".into(),
            kind: "celular".into(),
            photo: "/fotos/ana.jpg".into(),
        })
    }

    fn record(number: &str, direction: Direction, missed: bool, start: i64) -> CallRecord {
        CallRecord { number: number.into(), direction, missed, start, duration: 0 }
    }

    fn snap(path: &str, number: &str, state: CallState) -> CallSnapshot {
        CallSnapshot { path: path.into(), number: number.into(), direction: Direction::In, state }
    }

    #[test]
    fn titles_and_subtitles() {
        assert_eq!(build_title("Ana Souza", 1), "Ana Souza");
        assert_eq!(build_title("Ana Souza", 3), "Ana Souza (3)");
        assert_eq!(build_subtitle("celular", "14:32"), "celular, 14:32");
        assert_eq!(build_subtitle("", "ontem"), "ontem");
    }

    #[test]
    fn file_urls() {
        assert_eq!(build_file_url(""), "");
        assert_eq!(build_file_url("/fotos/ana.jpg"), "file:///fotos/ana.jpg");
        assert_eq!(build_file_url("file:///fotos/ana.jpg"), "file:///fotos/ana.jpg");
    }

    #[test]
    fn history_entries_with_contact_names() {
        let calls = [
            record("+55 67 99123-4567", Direction::In, true, TODAY_1432),
            record("67991234567", Direction::In, true, TODAY_1432 - 600),
            record("+55 11 98888-7777", Direction::Out, false, YESTERDAY),
            record("", Direction::In, true, YESTERDAY - 60),
        ];
        let items = build_history(&calls, ana, NOW, OFFSET);
        assert_eq!(items.len(), 3);
        assert_eq!(
            items[0],
            HistoryItem {
                index: 0,
                number: "+55 67 99123-4567".into(),
                title: "Ana Souza (2)".into(),
                subtitle: "celular, 14:32".into(),
                kind: CallKind::Missed,
                count: 2,
                has_contact: true,
            }
        );
        assert_eq!(items[1].index, 1);
        assert_eq!(items[1].title, "+55 11 98888-7777");
        assert_eq!(items[1].subtitle, "ontem");
        assert_eq!(items[1].kind, CallKind::Out);
        assert!(!items[1].has_contact);
        assert_eq!(items[2].title, PRIVATE_NUMBER);
    }

    #[test]
    fn history_serializes_kinds_for_qml() {
        let items = build_history(&[record("190", Direction::In, true, TODAY_1432)], ana, NOW, OFFSET);
        let json = serde_json::to_value(&items).unwrap();
        assert_eq!(json[0]["kind"], "missed");
        assert_eq!(json[0]["has_contact"], false);
    }

    #[test]
    fn the_call_on_screen() {
        let calls = [snap("/c/1", "190", CallState::Held), snap("/c/2", "+5567991234567", CallState::Active)];
        let view = build_call_view(&calls, ana, |path| (path == "/c/2").then_some(1000)).unwrap();
        assert_eq!(view.path, "/c/2");
        assert_eq!(view.name, "Ana Souza");
        assert_eq!(view.label, "celular");
        assert_eq!(view.photo, "file:///fotos/ana.jpg");
        assert_eq!(view.state, CallState::Active);
        assert_eq!(view.since, 1000);
        assert_eq!(view.others, 1);
    }

    #[test]
    fn an_unknown_caller_shows_the_number() {
        let view = build_call_view(&[snap("/c/3", "190", CallState::RingingIn)], ana, |_| None).unwrap();
        assert_eq!(view.name, "190");
        assert_eq!(view.label, "");
        assert_eq!(view.since, 0);
        assert_eq!(view.others, 0);
        let hidden = build_call_view(&[snap("/c/4", "", CallState::RingingIn)], ana, |_| None).unwrap();
        assert_eq!(hidden.name, PRIVATE_NUMBER);
    }

    #[test]
    fn no_call_no_view() {
        assert_eq!(build_call_view(&[], ana, |_| None), None);
        assert_eq!(build_call_view(&[snap("/c/5", "190", CallState::Terminated)], ana, |_| None), None);
    }
}
