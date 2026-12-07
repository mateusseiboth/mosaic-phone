//! ModemManager's voice calls: what its numbers mean, and which call the
//! screen should show.

use serde::Serialize;

use crate::history::Direction;

/// MMCallState.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CallState {
    Unknown,
    Dialing,
    RingingOut,
    RingingIn,
    Active,
    Held,
    Waiting,
    Terminated,
}

/// Indexed by the MMCallState value.
const MM_STATES: [CallState; 8] = [
    CallState::Unknown,
    CallState::Dialing,
    CallState::RingingOut,
    CallState::RingingIn,
    CallState::Active,
    CallState::Held,
    CallState::Waiting,
    CallState::Terminated,
];

impl CallState {
    pub fn from_mm(value: i32) -> Self {
        usize::try_from(value).ok().and_then(|i| MM_STATES.get(i).copied()).unwrap_or(CallState::Unknown)
    }

    /// Someone is calling us and we haven't answered.
    pub fn is_ringing_in(self) -> bool {
        matches!(self, CallState::RingingIn | CallState::Waiting)
    }

    /// Still a call (not over).
    pub fn is_live(self) -> bool {
        self != CallState::Terminated
    }

    /// Lower comes first on screen.
    fn rank(self) -> u8 {
        match self {
            CallState::RingingIn => 0,
            CallState::Waiting => 1,
            CallState::Active => 2,
            CallState::Dialing => 3,
            CallState::RingingOut => 4,
            CallState::Held => 5,
            CallState::Unknown => 6,
            CallState::Terminated => 7,
        }
    }
}

/// MMCallDirection (1 incoming, 2 outgoing). When the modem doesn't say,
/// a call ringing in is incoming and anything else ours.
pub fn direction_from_mm(value: i32, state: CallState) -> Direction {
    match (value, state.is_ringing_in()) {
        (1, _) => Direction::In,
        (2, _) => Direction::Out,
        (_, true) => Direction::In,
        (_, false) => Direction::Out,
    }
}

/// One call as the modem lists it right now.
#[derive(Debug, Clone, PartialEq)]
pub struct CallSnapshot {
    pub path: String,
    pub number: String,
    pub direction: Direction,
    pub state: CallState,
}

/// The call the screen is about: one ringing in first (to answer it), then
/// the one we're talking on, then one being dialed, then one on hold.
pub fn find_primary(calls: &[CallSnapshot]) -> Option<&CallSnapshot> {
    calls.iter().filter(|c| c.state.is_live()).min_by_key(|c| c.state.rank())
}

pub fn has_live(calls: &[CallSnapshot]) -> bool {
    calls.iter().any(|c| c.state.is_live())
}

/// D-Bus signals after which the call list may have changed.
pub fn is_call_signal(member: &str) -> bool {
    matches!(member, "CallAdded" | "CallDeleted" | "StateChanged")
}

// ---------------------------------------------------------------------------
// ModemManager on the system bus

pub mod bus {
    use std::collections::HashMap;

    use futures_util::StreamExt;
    use zbus::{Connection, MatchRule, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

    use super::{CallSnapshot, CallState, direction_from_mm, is_call_signal};
    use crate::dbus::proxy;

    const MM: &str = "org.freedesktop.ModemManager1";
    const MM_PATH: &str = "/org/freedesktop/ModemManager1";
    const VOICE: &str = "org.freedesktop.ModemManager1.Modem.Voice";
    const CALL: &str = "org.freedesktop.ModemManager1.Call";
    const MESSAGING: &str = "org.freedesktop.ModemManager1.Modem.Messaging";
    const SMS: &str = "org.freedesktop.ModemManager1.Sms";

    type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedVariant>>>;

    /// The first modem that can make voice calls.
    pub async fn find_modem(c: &Connection) -> Option<OwnedObjectPath> {
        let om = proxy(c, MM, MM_PATH, "org.freedesktop.DBus.ObjectManager").await.ok()?;
        let objects: ManagedObjects = om.call("GetManagedObjects", &()).await.ok()?;
        objects.into_iter().find(|(_, interfaces)| interfaces.contains_key(VOICE)).map(|(path, _)| path)
    }

    pub async fn list_calls(c: &Connection, modem: &str) -> zbus::Result<Vec<CallSnapshot>> {
        let voice = proxy(c, MM, modem, VOICE).await?;
        let paths: Vec<OwnedObjectPath> = voice.call("ListCalls", &()).await?;
        let mut calls = Vec::with_capacity(paths.len());
        for path in paths {
            if let Some(call) = read_call(c, path.as_str()).await {
                calls.push(call);
            }
        }
        Ok(calls)
    }

    async fn read_call(c: &Connection, path: &str) -> Option<CallSnapshot> {
        let call = proxy(c, MM, path, CALL).await.ok()?;
        let state = CallState::from_mm(call.get_property::<i32>("State").await.ok()?);
        let direction: i32 = call.get_property("Direction").await.unwrap_or(0);
        let number: String = call.get_property("Number").await.unwrap_or_default();
        Some(CallSnapshot { path: path.to_string(), number, direction: direction_from_mm(direction, state), state })
    }

    /// CreateCall({"number"}) then Start(); a call that didn't start is deleted.
    pub async fn dial(c: &Connection, modem: &str, number: &str) -> zbus::Result<()> {
        let voice = proxy(c, MM, modem, VOICE).await?;
        let mut props: HashMap<&str, Variant> = HashMap::new();
        props.insert("number", Variant::from(number));
        let path: OwnedObjectPath = voice.call("CreateCall", &(props,)).await?;
        let started = call_method(c, path.as_str(), "Start").await;
        if started.is_err() {
            let _ = voice.call::<_, _, ()>("DeleteCall", &(path,)).await;
        }
        started
    }

    /// Accept(), Hangup() and other argument-less methods of a call.
    pub async fn call_method(c: &Connection, path: &str, method: &str) -> zbus::Result<()> {
        proxy(c, MM, path, CALL).await?.call::<_, _, ()>(method, &()).await
    }

    pub async fn send_dtmf(c: &Connection, path: &str, tones: &str) -> zbus::Result<()> {
        proxy(c, MM, path, CALL).await?.call::<_, _, ()>("SendDtmf", &(tones,)).await
    }

    /// Puts the active call on hold and takes the held or waiting one.
    pub async fn hold_and_accept(c: &Connection, modem: &str) -> zbus::Result<()> {
        proxy(c, MM, modem, VOICE).await?.call::<_, _, ()>("HoldAndAccept", &()).await
    }

    /// The modem keeps ended calls until someone deletes them.
    pub async fn delete_call(c: &Connection, modem: &str, path: &str) -> zbus::Result<()> {
        let path = OwnedObjectPath::try_from(path.to_string())?;
        proxy(c, MM, modem, VOICE).await?.call::<_, _, ()>("DeleteCall", &(path,)).await
    }

    /// "Responder com mensagem": the same Create + Send the Messaging app uses.
    pub async fn send_sms(c: &Connection, modem: &str, number: &str, text: &str) -> zbus::Result<()> {
        let messaging = proxy(c, MM, modem, MESSAGING).await?;
        let mut props: HashMap<&str, Variant> = HashMap::new();
        props.insert("number", Variant::from(number));
        props.insert("text", Variant::from(text));
        let path: OwnedObjectPath = messaging.call("Create", &(props,)).await?;
        proxy(c, MM, path.as_str(), SMS).await?.call::<_, _, ()>("Send", &()).await
    }

    /// Calls `wake` whenever ModemManager signals a call change
    /// (Voice.CallAdded / CallDeleted, Call.StateChanged). Runs until the
    /// connection or the receiver goes away.
    pub async fn watch_calls(c: Connection, wake: impl Fn() -> bool) {
        let Ok(rule) = MatchRule::builder().msg_type(zbus::message::Type::Signal).path_namespace(MM_PATH).build()
        else {
            return;
        };
        let Ok(stream) = MessageStream::for_match_rule(rule, &c, None).await else { return };
        let mut stream = std::pin::pin!(stream);
        while let Some(message) = stream.next().await {
            let Ok(message) = message else { continue };
            let header = message.header();
            let member = header.member().map(|m| m.as_str().to_string()).unwrap_or_default();
            if is_call_signal(&member) && !wake() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(path: &str, direction: Direction, state: CallState) -> CallSnapshot {
        CallSnapshot { path: path.into(), number: "190".into(), direction, state }
    }

    #[test]
    fn maps_modem_manager_states() {
        let expected = [
            (0, CallState::Unknown),
            (1, CallState::Dialing),
            (2, CallState::RingingOut),
            (3, CallState::RingingIn),
            (4, CallState::Active),
            (5, CallState::Held),
            (6, CallState::Waiting),
            (7, CallState::Terminated),
            (8, CallState::Unknown),
            (-1, CallState::Unknown),
        ];
        for (value, state) in expected {
            assert_eq!(CallState::from_mm(value), state, "MMCallState {value}");
        }
    }

    #[test]
    fn ringing_in_and_live() {
        assert!(CallState::RingingIn.is_ringing_in());
        assert!(CallState::Waiting.is_ringing_in());
        assert!(!CallState::Active.is_ringing_in());
        assert!(CallState::Held.is_live());
        assert!(CallState::Unknown.is_live());
        assert!(!CallState::Terminated.is_live());
    }

    #[test]
    fn serializes_states_for_qml() {
        assert_eq!(serde_json::to_string(&CallState::RingingIn).unwrap(), "\"ringing_in\"");
    }

    #[test]
    fn maps_directions() {
        assert_eq!(direction_from_mm(1, CallState::Active), Direction::In);
        assert_eq!(direction_from_mm(2, CallState::RingingIn), Direction::Out);
        assert_eq!(direction_from_mm(0, CallState::RingingIn), Direction::In);
        assert_eq!(direction_from_mm(0, CallState::Dialing), Direction::Out);
    }

    #[test]
    fn a_call_ringing_in_comes_first() {
        let calls = [call("/a", Direction::Out, CallState::Active), call("/b", Direction::In, CallState::Waiting)];
        assert_eq!(find_primary(&calls).unwrap().path, "/b");
    }

    #[test]
    fn the_active_call_comes_before_one_on_hold() {
        let calls = [call("/a", Direction::Out, CallState::Held), call("/b", Direction::In, CallState::Active)];
        assert_eq!(find_primary(&calls).unwrap().path, "/b");
    }

    #[test]
    fn ended_calls_are_not_shown() {
        assert_eq!(find_primary(&[call("/a", Direction::In, CallState::Terminated)]), None);
        assert_eq!(find_primary(&[]), None);
        assert!(!has_live(&[call("/a", Direction::In, CallState::Terminated)]));
        assert!(has_live(&[call("/a", Direction::Out, CallState::Dialing)]));
    }

    #[test]
    fn call_signals() {
        assert!(is_call_signal("CallAdded"));
        assert!(is_call_signal("CallDeleted"));
        assert!(is_call_signal("StateChanged"));
        assert!(!is_call_signal("PropertiesChanged"));
    }
}
