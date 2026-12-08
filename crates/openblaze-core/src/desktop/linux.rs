//! Linux desktop control through small command-line utilities.

use std::process::Command;

use crate::desktop::{DesktopController, unsupported_action};
use crate::error::{Error, Result};
use crate::protocol::MediaAction;

/// Linux desktop controller.
#[derive(Debug, Default, Clone, Copy)]
pub struct LinuxDesktopController;

impl DesktopController for LinuxDesktopController {
    fn handle_media(&self, action: MediaAction) -> Result<()> {
        match action {
            MediaAction::PlayPause => run("playerctl", &["play-pause"]),
            MediaAction::Next => run("playerctl", &["next"]),
            MediaAction::Previous => run("playerctl", &["previous"]),
            MediaAction::VolumeUp => run_volume("5%+"),
            MediaAction::VolumeDown => run_volume("5%-"),
            MediaAction::Unknown(_) => Err(unsupported_action(&action)),
        }
    }

    fn handle_find_phone(&self) -> Result<()> {
        match run(
            "notify-send",
            &["OpenBlaze", "Find phone request from watch"],
        ) {
            Ok(()) => Ok(()),
            Err(_) => {
                eprint!("\x07");
                Ok(())
            }
        }
    }
}

fn run_volume(delta: &str) -> Result<()> {
    let wpctl_error = match run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", delta]) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };

    match run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", delta]) {
        Ok(()) => Ok(()),
        Err(pactl_error) => Err(Error::Protocol(format!(
            "volume control failed: wpctl: {wpctl_error}; pactl: {pactl_error}"
        ))),
    }
}

fn run(program: &str, arguments: &[&str]) -> Result<()> {
    let output = Command::new(program)
        .args(arguments)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Error::Protocol(format!("{program} is not installed"))
            } else {
                Error::Protocol(format!("failed to run {program}: {error}"))
            }
        })?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        Err(Error::Protocol(if detail.is_empty() {
            format!("{program} exited with {}", output.status)
        } else {
            format!("{program} failed: {detail}")
        }))
    }
}
