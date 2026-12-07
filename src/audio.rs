//! Call audio, another strategy: callaudiod (org.mobian_project.CallAudio
//! on the session bus) routes the modem's audio, the speaker and the
//! microphone; the volume goes through `wpctl` like the shell's. Demo mode
//! touches nothing.

use std::process::Command;

use crate::dbus::proxy;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioAction {
    /// A call started (true) or the last one ended (false).
    CallMode(bool),
    Speaker(bool),
    Mute(bool),
    /// 0.0 to 1.0.
    Volume(f64),
}

pub trait Audio {
    /// Applies `action`; returns the volume when it is known afterwards.
    fn apply(&mut self, action: AudioAction) -> Option<f64>;
}

/// `wpctl get-volume` prints "Volume: 0.40" (and " [MUTED]" when muted).
pub fn parse_wpctl_volume(text: &str) -> Option<f64> {
    text.trim().strip_prefix("Volume:")?.split_whitespace().next()?.parse().ok()
}

pub fn clamp_volume(level: f64) -> f64 {
    // max() drops NaN.
    level.max(0.0).min(1.0)
}

/// The factory: nothing in demo mode, callaudiod + wpctl otherwise.
pub fn create_audio(demo: bool) -> Box<dyn Audio> {
    match demo {
        true => Box::new(SilentAudio::default()),
        false => Box::new(CallAudio::connect()),
    }
}

// ---------------------------------------------------------------------------
// Demo

pub struct SilentAudio {
    volume: f64,
}

impl Default for SilentAudio {
    fn default() -> Self {
        Self { volume: 0.6 }
    }
}

impl Audio for SilentAudio {
    fn apply(&mut self, action: AudioAction) -> Option<f64> {
        match action {
            AudioAction::Volume(level) => {
                self.volume = clamp_volume(level);
                Some(self.volume)
            }
            AudioAction::CallMode(true) => Some(self.volume),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// callaudiod + wpctl

const CALLAUDIO: &str = "org.mobian_project.CallAudio";
const CALLAUDIO_PATH: &str = "/org/mobian_project/CallAudio";
const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const SOURCE: &str = "@DEFAULT_AUDIO_SOURCE@";

pub struct CallAudio {
    session: Option<zbus::Connection>,
}

impl CallAudio {
    pub fn connect() -> Self {
        Self { session: zbus::block_on(zbus::Connection::session()).ok() }
    }

    /// Calls a callaudiod method; false when it isn't running or said no.
    fn callaudio<B>(&self, method: &str, arg: B) -> bool
    where
        B: serde::Serialize + zbus::Type,
    {
        let Some(c) = &self.session else { return false };
        zbus::block_on(call_callaudio(c, method, arg)).unwrap_or(false)
    }
}

async fn call_callaudio<B>(c: &zbus::Connection, method: &str, arg: B) -> zbus::Result<bool>
where
    B: serde::Serialize + zbus::Type,
{
    proxy(c, CALLAUDIO, CALLAUDIO_PATH, CALLAUDIO).await?.call::<_, _, bool>(method, &(arg,)).await
}

impl Audio for CallAudio {
    fn apply(&mut self, action: AudioAction) -> Option<f64> {
        match action {
            AudioAction::CallMode(on) => {
                // CALL_AUDIO_MODE_DEFAULT = 0, CALL_AUDIO_MODE_CALL = 1.
                self.callaudio("SelectMode", u32::from(on));
                on.then(read_volume).flatten()
            }
            AudioAction::Speaker(on) => {
                self.callaudio("EnableSpeaker", on);
                None
            }
            AudioAction::Mute(on) => {
                // Without callaudiod, mute the default microphone instead.
                if !self.callaudio("MuteMic", on) {
                    wpctl(&["set-mute", SOURCE, if on { "1" } else { "0" }]);
                }
                None
            }
            AudioAction::Volume(level) => {
                let level = clamp_volume(level);
                wpctl(&["set-volume", SINK, &format!("{level:.2}")]);
                Some(level)
            }
        }
    }
}

fn read_volume() -> Option<f64> {
    wpctl(&["get-volume", SINK]).and_then(|text| parse_wpctl_volume(&text))
}

fn wpctl(args: &[&str]) -> Option<String> {
    let out = Command::new("wpctl").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_wpctl_volume() {
        assert_eq!(parse_wpctl_volume("Volume: 0.40\n"), Some(0.40));
        assert_eq!(parse_wpctl_volume("Volume: 1.00 [MUTED]"), Some(1.0));
        assert_eq!(parse_wpctl_volume(""), None);
        assert_eq!(parse_wpctl_volume("Volume: alto"), None);
        assert_eq!(parse_wpctl_volume("0.40"), None);
    }

    #[test]
    fn volume_stays_between_zero_and_one() {
        assert_eq!(clamp_volume(-0.5), 0.0);
        assert_eq!(clamp_volume(0.3), 0.3);
        assert_eq!(clamp_volume(1.7), 1.0);
        assert_eq!(clamp_volume(f64::NAN), 0.0);
    }

    #[test]
    fn demo_audio_remembers_the_volume() {
        let mut audio = SilentAudio::default();
        assert_eq!(audio.apply(AudioAction::Volume(0.25)), Some(0.25));
        assert_eq!(audio.apply(AudioAction::CallMode(true)), Some(0.25));
        assert_eq!(audio.apply(AudioAction::Speaker(true)), None);
        assert_eq!(audio.apply(AudioAction::Volume(3.0)), Some(1.0));
    }
}
