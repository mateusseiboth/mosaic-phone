//! Opening the People app (org.mosaic.People): `gtk-launch` with its
//! desktop id, or its binary when gtk-launch isn't there. A number to save
//! goes along as a `tel:` URI. The app inherits our WAYLAND_DISPLAY, so it
//! opens inside the shell like any other.

use std::process::{Command, Stdio};

use crate::number::sanitize_dial;

const SCRIPT: &str = r#"gtk-launch org.mosaic.People "$@" || exec mosaic-people "$@""#;

/// Arguments for `/bin/sh`: the script, then "sh" as $0 and the URI as $1.
pub fn build_people_args(number: &str) -> Vec<String> {
    let dialable = sanitize_dial(number);
    let uri = (!dialable.is_empty()).then(|| format!("tel:{dialable}"));
    ["-c", SCRIPT, "sh"].into_iter().map(String::from).chain(uri).collect()
}

/// Starts People and reaps it in the background.
pub fn open_people(number: &str) {
    let spawned = Command::new("/bin/sh")
        .args(build_people_args(number))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn();
    let Ok(mut child) = spawned else { return };
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_people_without_a_number() {
        assert_eq!(build_people_args(""), vec!["-c".to_string(), SCRIPT.to_string(), "sh".to_string()]);
        assert_eq!(build_people_args("abc"), vec!["-c".to_string(), SCRIPT.to_string(), "sh".to_string()]);
    }

    #[test]
    fn passes_the_number_as_a_tel_uri() {
        let args = build_people_args("+55 (67) 99123-4567");
        assert_eq!(args.len(), 4);
        assert_eq!(args[3], "tel:+5567991234567");
    }
}
