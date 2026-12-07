//! What places and answers calls. A `Backend` strategy: ModemManager on
//! the system bus, a pretend modem for demo mode (MOSAIC_PHONE_DEMO=1), or
//! nothing when there's no system bus. `create_backend` picks one.

use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::audio::AudioAction;
use crate::clock;
use crate::history::Direction;
use crate::modem::{CallSnapshot, CallState, bus, has_live};

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Dial { number: String },
    Accept { path: String },
    /// Answer a call waiting while we talk on another (the current one goes on hold).
    AcceptWaiting,
    /// "espera": hold the active call, or take back the held one.
    ToggleHold,
    Hangup { path: String },
    SendDtmf { path: String, tones: String },
    SendSms { number: String, text: String },
    /// Demo mode only: someone calls us.
    SimulateIncoming { number: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    NoModem,
    /// The modem said no; the detail is for the log.
    Refused(String),
}

impl Failure {
    /// For the log.
    pub fn detail(&self) -> &str {
        match self {
            Failure::NoModem => "no modem",
            Failure::Refused(detail) => detail,
        }
    }
}

/// What the worker thread is asked to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// The modem signalled a change: read the calls again.
    Refresh,
    Run(Action),
    Audio(AudioAction),
}

pub trait Backend {
    /// Every call the modem lists, ended ones included.
    fn calls(&mut self) -> Vec<CallSnapshot>;
    fn run(&mut self, action: Action) -> Result<(), Failure>;
}

/// What the user reads when an action fails.
pub fn describe_failure(action: &Action, failure: &Failure) -> &'static str {
    match failure {
        Failure::NoModem => "Nenhum modem encontrado.",
        Failure::Refused(_) => describe_refusal(action),
    }
}

fn describe_refusal(action: &Action) -> &'static str {
    match action {
        Action::Dial { .. } => "Não foi possível fazer a ligação.",
        Action::Accept { .. } | Action::AcceptWaiting => "Não foi possível atender.",
        Action::ToggleHold => "Não foi possível colocar a chamada em espera.",
        Action::Hangup { .. } => "Não foi possível encerrar a chamada.",
        Action::SendDtmf { .. } => "Não foi possível enviar o tom.",
        Action::SendSms { .. } => "Não foi possível enviar a mensagem.",
        Action::SimulateIncoming { .. } => "Disponível só no modo de demonstração.",
    }
}

/// "atender": a call waiting behind another needs HoldAndAccept.
pub fn accept_action(call: &CallSnapshot) -> Action {
    match call.state {
        CallState::Waiting => Action::AcceptWaiting,
        _ => Action::Accept { path: call.path.clone() },
    }
}

/// How long the worker waits for a command or a modem signal before it
/// reads the calls again anyway.
pub fn poll_interval(calls: &[CallSnapshot]) -> Duration {
    match has_live(calls) {
        true => Duration::from_secs(1),
        false => Duration::from_secs(3),
    }
}

/// The factory: the pretend modem in demo mode, ModemManager otherwise
/// (or nothing, when the system bus can't be reached).
pub fn create_backend(demo: bool, wake: Sender<Command>) -> Box<dyn Backend> {
    match demo {
        true => Box::new(DemoBackend::default()),
        false => create_modem_backend(wake),
    }
}

fn create_modem_backend(wake: Sender<Command>) -> Box<dyn Backend> {
    match ModemBackend::connect(wake) {
        Some(modem) => Box::new(modem),
        None => Box::new(OfflineBackend),
    }
}

// ---------------------------------------------------------------------------
// ModemManager

pub struct ModemBackend {
    conn: zbus::Connection,
    /// Found on first use and again after the modem goes away.
    modem: Option<String>,
}

impl ModemBackend {
    /// Connects to the system bus and starts listening for call signals,
    /// which send `Command::Refresh` through `wake`.
    pub fn connect(wake: Sender<Command>) -> Option<Self> {
        // After block_on returns, zbus's helper thread keeps the connection running.
        let conn = zbus::block_on(zbus::Connection::system()).ok()?;
        let listener = conn.clone();
        std::thread::spawn(move || {
            zbus::block_on(bus::watch_calls(listener, move || wake.send(Command::Refresh).is_ok()));
        });
        Some(Self { conn, modem: None })
    }

    fn modem(&mut self) -> Result<String, Failure> {
        if self.modem.is_none() {
            self.modem = zbus::block_on(bus::find_modem(&self.conn)).map(|path| path.to_string());
        }
        self.modem.clone().ok_or(Failure::NoModem)
    }

    /// ModemManager keeps ended calls until someone deletes them. They were
    /// already reported in this round, so the history has them.
    fn delete_ended(&self, modem: &str, calls: &[CallSnapshot]) {
        calls.iter().filter(|c| c.state == CallState::Terminated).for_each(|c| {
            let _ = zbus::block_on(bus::delete_call(&self.conn, modem, &c.path));
        });
    }
}

impl Backend for ModemBackend {
    fn calls(&mut self) -> Vec<CallSnapshot> {
        let Ok(modem) = self.modem() else { return Vec::new() };
        match zbus::block_on(bus::list_calls(&self.conn, &modem)) {
            Ok(calls) => {
                self.delete_ended(&modem, &calls);
                calls
            }
            Err(_) => {
                self.modem = None;
                Vec::new()
            }
        }
    }

    fn run(&mut self, action: Action) -> Result<(), Failure> {
        let modem = self.modem()?;
        zbus::block_on(run_on_modem(&self.conn, &modem, action)).map_err(|e| Failure::Refused(e.to_string()))
    }
}

async fn run_on_modem(c: &zbus::Connection, modem: &str, action: Action) -> zbus::Result<()> {
    match action {
        Action::Dial { number } => bus::dial(c, modem, &number).await,
        Action::Accept { path } => bus::call_method(c, &path, "Accept").await,
        Action::AcceptWaiting | Action::ToggleHold => bus::hold_and_accept(c, modem).await,
        Action::Hangup { path } => bus::call_method(c, &path, "Hangup").await,
        Action::SendDtmf { path, tones } => bus::send_dtmf(c, &path, &tones).await,
        Action::SendSms { number, text } => bus::send_sms(c, modem, &number, &text).await,
        Action::SimulateIncoming { .. } => Err(zbus::Error::Failure("só no modo de demonstração".into())),
    }
}

// ---------------------------------------------------------------------------
// No system bus: nothing to list, every action fails.

pub struct OfflineBackend;

impl Backend for OfflineBackend {
    fn calls(&mut self) -> Vec<CallSnapshot> {
        Vec::new()
    }

    fn run(&mut self, _action: Action) -> Result<(), Failure> {
        Err(Failure::NoModem)
    }
}

// ---------------------------------------------------------------------------
// Demo: a pretend modem. Outgoing calls ring for a moment and are answered.

struct DemoCall {
    snapshot: CallSnapshot,
    /// While set, the call is still being put through (dialing, ringing).
    dialed_at: Option<i64>,
}

#[derive(Default)]
pub struct DemoBackend {
    calls: Vec<DemoCall>,
    next_id: u32,
}

/// An outgoing demo call: dialing for a second, ringing for two, then answered.
fn demo_outgoing_state(elapsed: i64) -> CallState {
    match elapsed {
        e if e < 1 => CallState::Dialing,
        e if e < 3 => CallState::RingingOut,
        _ => CallState::Active,
    }
}

impl DemoCall {
    fn advance(&mut self, now: i64) {
        let Some(dialed_at) = self.dialed_at else { return };
        self.snapshot.state = demo_outgoing_state(now - dialed_at);
        if self.snapshot.state == CallState::Active {
            self.dialed_at = None;
        }
    }
}

impl DemoBackend {
    pub fn calls_at(&mut self, now: i64) -> Vec<CallSnapshot> {
        self.calls.iter_mut().for_each(|call| call.advance(now));
        let snapshots = self.calls.iter().map(|call| call.snapshot.clone()).collect();
        // Like ModemManager after we delete them: an ended call is listed once.
        self.calls.retain(|call| call.snapshot.state != CallState::Terminated);
        snapshots
    }

    pub fn run_at(&mut self, action: Action, now: i64) -> Result<(), Failure> {
        match action {
            Action::Dial { number } => self.add(number, Direction::Out, CallState::Dialing, Some(now)),
            Action::SimulateIncoming { number } => {
                let state = match self.is_busy() {
                    true => CallState::Waiting,
                    false => CallState::RingingIn,
                };
                self.add(number, Direction::In, state, None)
            }
            Action::Accept { path } => self.set_state(&path, CallState::Active),
            Action::Hangup { path } => self.set_state(&path, CallState::Terminated),
            Action::AcceptWaiting | Action::ToggleHold => {
                self.swap_held();
                Ok(())
            }
            Action::SendDtmf { .. } | Action::SendSms { .. } => Ok(()),
        }
    }

    fn is_busy(&self) -> bool {
        self.calls.iter().any(|call| call.snapshot.state.is_live())
    }

    fn add(&mut self, number: String, direction: Direction, state: CallState, dialed_at: Option<i64>) -> Result<(), Failure> {
        if number.is_empty() {
            return Err(Failure::Refused("número vazio".into()));
        }
        self.next_id += 1;
        let path = format!("/org/mosaic/Demo/Call/{}", self.next_id);
        self.calls.push(DemoCall { snapshot: CallSnapshot { path, number, direction, state }, dialed_at });
        Ok(())
    }

    fn set_state(&mut self, path: &str, state: CallState) -> Result<(), Failure> {
        let call = self
            .calls
            .iter_mut()
            .find(|call| call.snapshot.path == path)
            .ok_or_else(|| Failure::Refused(format!("chamada desconhecida: {path}")))?;
        call.snapshot.state = state;
        call.dialed_at = None;
        Ok(())
    }

    /// The active call goes on hold; the held or waiting one becomes active.
    fn swap_held(&mut self) {
        for call in &mut self.calls {
            call.snapshot.state = match call.snapshot.state {
                CallState::Active => CallState::Held,
                CallState::Held | CallState::Waiting => CallState::Active,
                other => other,
            };
        }
    }
}

impl Backend for DemoBackend {
    fn calls(&mut self) -> Vec<CallSnapshot> {
        self.calls_at(clock::now())
    }

    fn run(&mut self, action: Action) -> Result<(), Failure> {
        self.run_at(action, clock::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(state: CallState) -> CallSnapshot {
        CallSnapshot { path: "/c/1".into(), number: "190".into(), direction: Direction::In, state }
    }

    fn states(demo: &mut DemoBackend, now: i64) -> Vec<CallState> {
        demo.calls_at(now).into_iter().map(|c| c.state).collect()
    }

    #[test]
    fn failures_read_as_short_sentences() {
        let dial = Action::Dial { number: "190".into() };
        assert_eq!(describe_failure(&dial, &Failure::NoModem), "Nenhum modem encontrado.");
        assert_eq!(describe_failure(&dial, &Failure::Refused("x".into())), "Não foi possível fazer a ligação.");
        let hangup = Action::Hangup { path: "/c/1".into() };
        assert_eq!(describe_failure(&hangup, &Failure::Refused("x".into())), "Não foi possível encerrar a chamada.");
        assert_eq!(describe_failure(&Action::AcceptWaiting, &Failure::Refused("x".into())), "Não foi possível atender.");
    }

    #[test]
    fn accepting_a_waiting_call_holds_the_current_one() {
        assert_eq!(accept_action(&snap(CallState::RingingIn)), Action::Accept { path: "/c/1".into() });
        assert_eq!(accept_action(&snap(CallState::Waiting)), Action::AcceptWaiting);
    }

    #[test]
    fn polls_faster_during_a_call() {
        assert_eq!(poll_interval(&[]), Duration::from_secs(3));
        assert_eq!(poll_interval(&[snap(CallState::Terminated)]), Duration::from_secs(3));
        assert_eq!(poll_interval(&[snap(CallState::Active)]), Duration::from_secs(1));
    }

    #[test]
    fn a_demo_call_dials_rings_and_is_answered() {
        let mut demo = DemoBackend::default();
        demo.run_at(Action::Dial { number: "190".into() }, 10).unwrap();
        let calls = demo.calls_at(10);
        assert_eq!(calls[0].number, "190");
        assert_eq!(calls[0].direction, Direction::Out);
        assert_eq!(calls[0].state, CallState::Dialing);
        assert_eq!(states(&mut demo, 11), vec![CallState::RingingOut]);
        assert_eq!(states(&mut demo, 13), vec![CallState::Active]);
        assert_eq!(states(&mut demo, 60), vec![CallState::Active]);
    }

    #[test]
    fn a_demo_call_hung_up_is_reported_once() {
        let mut demo = DemoBackend::default();
        demo.run_at(Action::Dial { number: "190".into() }, 0).unwrap();
        let path = demo.calls_at(0)[0].path.clone();
        demo.run_at(Action::Hangup { path }, 1).unwrap();
        assert_eq!(states(&mut demo, 1), vec![CallState::Terminated]);
        assert!(states(&mut demo, 2).is_empty());
    }

    #[test]
    fn a_demo_incoming_call_is_answered() {
        let mut demo = DemoBackend::default();
        demo.run_at(Action::SimulateIncoming { number: "+5567991234567".into() }, 0).unwrap();
        let call = demo.calls_at(0).remove(0);
        assert_eq!((call.direction, call.state), (Direction::In, CallState::RingingIn));
        demo.run_at(Action::Accept { path: call.path }, 1).unwrap();
        assert_eq!(states(&mut demo, 1), vec![CallState::Active]);
    }

    #[test]
    fn demo_hold_is_not_undone_by_the_dialing_timer() {
        let mut demo = DemoBackend::default();
        demo.run_at(Action::Dial { number: "190".into() }, 0).unwrap();
        assert_eq!(states(&mut demo, 3), vec![CallState::Active]);
        demo.run_at(Action::ToggleHold, 4).unwrap();
        assert_eq!(states(&mut demo, 5), vec![CallState::Held]);
        demo.run_at(Action::ToggleHold, 6).unwrap();
        assert_eq!(states(&mut demo, 7), vec![CallState::Active]);
    }

    #[test]
    fn demo_accepting_a_waiting_call_holds_the_other() {
        let mut demo = DemoBackend::default();
        demo.run_at(Action::Dial { number: "190".into() }, 0).unwrap();
        demo.calls_at(3);
        demo.run_at(Action::SimulateIncoming { number: "192".into() }, 4).unwrap();
        assert_eq!(states(&mut demo, 4), vec![CallState::Active, CallState::Waiting]);
        demo.run_at(Action::AcceptWaiting, 5).unwrap();
        assert_eq!(states(&mut demo, 5), vec![CallState::Held, CallState::Active]);
    }

    #[test]
    fn demo_unknown_calls_are_refused() {
        let mut demo = DemoBackend::default();
        assert!(demo.run_at(Action::Accept { path: "/nope".into() }, 0).is_err());
        assert!(demo.run_at(Action::Dial { number: "".into() }, 0).is_err());
    }
}
