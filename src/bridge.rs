//! `Phone` QML element: the history and the call on screen as JSON, and
//! the actions on them. Modem and audio work runs on a worker thread; the
//! QObject only ever changes on the Qt thread.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("app_id.h");
        fn set_desktop_file_name(name: &QString);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// History entries, newest first (see `view::HistoryItem`).
        #[qproperty(QString, history_json)]
        /// The call on screen (see `view::CallView`), "{}" when there is none.
        #[qproperty(QString, call_json)]
        #[qproperty(bool, muted)]
        #[qproperty(bool, speaker)]
        /// Output volume, 0 to 1.
        #[qproperty(f64, volume)]
        type Phone = super::PhoneRust;

        #[qinvokable]
        fn dial(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn accept(self: Pin<&mut Phone>);
        #[qinvokable]
        fn hangup(self: Pin<&mut Phone>);
        #[qinvokable]
        fn send_tone(self: Pin<&mut Phone>, tone: &QString);
        #[qinvokable]
        fn toggle_hold(self: Pin<&mut Phone>);
        #[qinvokable]
        fn toggle_mute(self: Pin<&mut Phone>);
        #[qinvokable]
        fn toggle_speaker(self: Pin<&mut Phone>);
        #[qinvokable]
        fn change_volume(self: Pin<&mut Phone>, level: f64);
        #[qinvokable]
        fn reply_with_message(self: Pin<&mut Phone>, text: &QString);
        #[qinvokable]
        fn delete_entry(self: Pin<&mut Phone>, index: i32);
        #[qinvokable]
        fn clear_history(self: Pin<&mut Phone>);
        #[qinvokable]
        fn open_people(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn refresh(self: Pin<&mut Phone>, utc_offset: i32);
        #[qinvokable]
        fn simulate_incoming(self: Pin<&mut Phone>, number: &QString);
        #[qinvokable]
        fn format_duration(self: &Phone, secs: i32) -> QString;

        #[qsignal]
        fn failed(self: Pin<&mut Phone>, message: &QString);
    }

    impl cxx_qt::Threading for Phone {}
    impl cxx_qt::Initialize for Phone {}
}

use core::pin::Pin;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::audio::{self, Audio, AudioAction};
use crate::backend::{self, Action, Backend, Command};
use crate::clock;
use crate::contacts::ContactBook;
use crate::demo;
use crate::history::CallStore;
use crate::modem::{CallSnapshot, find_primary, has_live};
use crate::number::{sanitize_dial, sanitize_tones};
use crate::people;
use crate::tracker::CallTracker;
use crate::view;

#[derive(Default)]
pub struct PhoneRust {
    history_json: QString,
    call_json: QString,
    muted: bool,
    speaker: bool,
    volume: f64,
    store: CallStore,
    contacts: ContactBook,
    tracker: CallTracker,
    /// What the modem listed last.
    calls: Vec<CallSnapshot>,
    utc_offset: i64,
    commands: Option<Sender<Command>>,
}

impl cxx_qt::Initialize for qobject::Phone {
    fn initialize(mut self: Pin<&mut Self>) {
        let is_demo = demo::is_demo();
        {
            let mut r = self.as_mut().rust_mut();
            r.store = CallStore::open(is_demo);
            r.contacts = ContactBook::open(is_demo);
            r.volume = 0.6;
        }
        self.as_mut().publish();

        let (tx, rx) = mpsc::channel::<Command>();
        self.as_mut().rust_mut().commands = Some(tx.clone());
        let qt = self.qt_thread();
        std::thread::spawn(move || run_worker(is_demo, rx, tx, qt));
    }
}

// ---------------------------------------------------------------------------
// Worker thread: owns the backend and the audio, reads the calls whenever
// the modem signals (or every few seconds) and runs what QML asks for.

fn run_worker(demo: bool, commands: Receiver<Command>, wake: Sender<Command>, qt: CxxQtThread<qobject::Phone>) {
    let mut backend = backend::create_backend(demo, wake);
    let mut audio = audio::create_audio(demo);
    let mut last: Option<Vec<CallSnapshot>> = None;
    loop {
        let calls = backend.calls();
        if last.as_ref() != Some(&calls) {
            let fresh = calls.clone();
            let _ = qt.queue(move |o| o.on_calls(fresh));
        }
        let wait = backend::poll_interval(&calls);
        last = Some(calls);
        match commands.recv_timeout(wait) {
            Ok(command) => execute(command, backend.as_mut(), audio.as_mut(), &qt),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn execute(command: Command, backend: &mut dyn Backend, audio: &mut dyn Audio, qt: &CxxQtThread<qobject::Phone>) {
    match command {
        Command::Refresh => {}
        Command::Run(action) => run_action(action, backend, qt),
        Command::Audio(action) => {
            let Some(level) = audio.apply(action) else { return };
            let _ = qt.queue(move |o| o.set_volume(level));
        }
    }
}

fn run_action(action: Action, backend: &mut dyn Backend, qt: &CxxQtThread<qobject::Phone>) {
    let Err(failure) = backend.run(action.clone()) else { return };
    eprintln!("mosaic-phone: {action:?} failed: {}", failure.detail());
    let message = backend::describe_failure(&action, &failure);
    let _ = qt.queue(move |o| o.failed(&QString::from(message)));
}

// ---------------------------------------------------------------------------
// Qt thread

impl qobject::Phone {
    fn send_command(&self, command: Command) {
        let Some(tx) = &self.commands else { return };
        let _ = tx.send(command);
    }

    fn run(&self, action: Action) {
        self.send_command(Command::Run(action));
    }

    fn primary(&self) -> Option<CallSnapshot> {
        find_primary(&self.calls).cloned()
    }

    fn publish(mut self: Pin<&mut Self>) {
        let now = clock::now();
        self.as_mut().rust_mut().contacts.refresh();
        let history = view::build_history(&self.store.calls, |n| self.contacts.find(n), now, self.utc_offset);
        let call = view::build_call_view(&self.calls, |n| self.contacts.find(n), |p| self.tracker.answered_at(p));
        let history_json = serde_json::to_string(&history).unwrap_or_else(|_| "[]".into());
        let call_json = call.and_then(|c| serde_json::to_string(&c).ok()).unwrap_or_else(|| "{}".into());
        // Only on change: a new history string rebuilds the list (and its scroll).
        let history_json = QString::from(&history_json);
        if history_json != self.history_json {
            self.as_mut().set_history_json(history_json);
        }
        self.as_mut().set_call_json(QString::from(&call_json));
    }

    fn on_calls(mut self: Pin<&mut Self>, calls: Vec<CallSnapshot>) {
        let was_live = has_live(&self.calls);
        let is_live = has_live(&calls);
        {
            let mut r = self.as_mut().rust_mut();
            let ended = r.tracker.observe(&calls, clock::now());
            r.store.add(ended);
            r.calls = calls;
        }
        if was_live != is_live {
            self.as_mut().on_call_mode(is_live);
        }
        self.publish();
    }

    /// The first call started or the last one ended.
    fn on_call_mode(mut self: Pin<&mut Self>, live: bool) {
        self.send_command(Command::Audio(AudioAction::CallMode(live)));
        if live {
            return;
        }
        self.as_mut().set_muted(false);
        self.as_mut().set_speaker(false);
    }

    fn dial(self: Pin<&mut Self>, number: &QString) {
        let number = sanitize_dial(&number.to_string());
        if number.is_empty() {
            return;
        }
        self.run(Action::Dial { number });
    }

    fn accept(self: Pin<&mut Self>) {
        let Some(call) = self.primary() else { return };
        self.run(backend::accept_action(&call));
    }

    fn hangup(self: Pin<&mut Self>) {
        let Some(call) = self.primary() else { return };
        self.run(Action::Hangup { path: call.path });
    }

    fn send_tone(self: Pin<&mut Self>, tone: &QString) {
        let tones = sanitize_tones(&tone.to_string());
        let Some(call) = self.primary() else { return };
        if tones.is_empty() {
            return;
        }
        self.run(Action::SendDtmf { path: call.path, tones });
    }

    fn toggle_hold(self: Pin<&mut Self>) {
        self.run(Action::ToggleHold);
    }

    fn toggle_mute(mut self: Pin<&mut Self>) {
        let muted = !self.muted;
        self.as_mut().set_muted(muted);
        self.send_command(Command::Audio(AudioAction::Mute(muted)));
    }

    fn toggle_speaker(mut self: Pin<&mut Self>) {
        let speaker = !self.speaker;
        self.as_mut().set_speaker(speaker);
        self.send_command(Command::Audio(AudioAction::Speaker(speaker)));
    }

    fn change_volume(mut self: Pin<&mut Self>, level: f64) {
        let level = audio::clamp_volume(level);
        self.as_mut().set_volume(level);
        self.send_command(Command::Audio(AudioAction::Volume(level)));
    }

    /// Sends `text` to whoever is calling and turns the call down.
    fn reply_with_message(self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        let Some(call) = self.primary() else { return };
        if text.trim().is_empty() || call.number.is_empty() {
            return;
        }
        self.run(Action::SendSms { number: call.number.clone(), text });
        self.run(Action::Hangup { path: call.path });
    }

    fn delete_entry(mut self: Pin<&mut Self>, index: i32) {
        let Ok(index) = usize::try_from(index) else { return };
        self.as_mut().rust_mut().store.remove_group(index);
        self.publish();
    }

    fn clear_history(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().store.clear();
        self.publish();
    }

    fn open_people(self: Pin<&mut Self>, number: &QString) {
        people::open_people(&number.to_string());
    }

    /// Re-reads the contacts and re-formats the times. `utc_offset` is
    /// local time minus UTC, in seconds.
    fn refresh(mut self: Pin<&mut Self>, utc_offset: i32) {
        self.as_mut().rust_mut().utc_offset = i64::from(utc_offset);
        self.publish();
    }

    /// Demo mode: pretend someone calls.
    fn simulate_incoming(self: Pin<&mut Self>, number: &QString) {
        self.run(Action::SimulateIncoming { number: number.to_string() });
    }

    fn format_duration(&self, secs: i32) -> QString {
        QString::from(&clock::format_duration(i64::from(secs)))
    }
}
