//! Cross-platform desktop actions for watch events.

use std::sync::Mutex;

use crate::error::{Error, Result};
use crate::protocol::{MediaAction, WatchEvent};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::LinuxDesktopController as SystemDesktopController;
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub use unsupported::UnsupportedDesktopController as SystemDesktopController;
#[cfg(target_os = "windows")]
pub use windows::WindowsDesktopController as SystemDesktopController;

/// Executes desktop actions for decoded watch events.
pub trait DesktopController: Send + Sync + std::fmt::Debug {
    /// Handles a media action.
    ///
    /// # Errors
    ///
    /// Returns an error when the platform cannot perform the action.
    fn handle_media(&self, action: MediaAction) -> Result<()>;

    /// Handles a find-phone request.
    ///
    /// # Errors
    ///
    /// Returns an error when the platform cannot perform the action.
    fn handle_find_phone(&self) -> Result<()>;

    /// Dispatches one watch event.
    ///
    /// Returns `Ok(true)` when the event was handled and `Ok(false)` when the
    /// event type is unknown.
    ///
    /// # Errors
    ///
    /// Returns an error when a handled action fails.
    fn handle_event(&self, event: &WatchEvent) -> Result<bool> {
        match event {
            WatchEvent::MediaControl(action) => {
                self.handle_media(*action)?;
                Ok(true)
            }
            WatchEvent::FindPhone => {
                self.handle_find_phone()?;
                Ok(true)
            }
            WatchEvent::Unknown { .. } => Ok(false),
        }
    }
}

/// In-memory controller for tests.
///
/// It records every action and never touches the operating system.
#[derive(Debug, Default)]
pub struct MockDesktopController {
    media: Mutex<Vec<MediaAction>>,
    find_phone: Mutex<usize>,
}

impl MockDesktopController {
    /// Returns the recorded media actions.
    #[must_use]
    pub fn media_actions(&self) -> Vec<MediaAction> {
        self.media
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Returns how many find-phone requests were recorded.
    #[must_use]
    pub fn find_phone_count(&self) -> usize {
        *self
            .find_phone
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl DesktopController for MockDesktopController {
    fn handle_media(&self, action: MediaAction) -> Result<()> {
        self.media
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(action);
        Ok(())
    }

    fn handle_find_phone(&self) -> Result<()> {
        *self
            .find_phone
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
        Ok(())
    }
}

/// Returns an error for platform-independent misuse.
pub(crate) fn unsupported_action(action: &MediaAction) -> Error {
    Error::Protocol(format!("desktop control does not support {action}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_records_media_actions() {
        let controller = MockDesktopController::default();
        controller
            .handle_media(MediaAction::PlayPause)
            .expect("media");
        controller.handle_media(MediaAction::Next).expect("media");
        assert_eq!(
            controller.media_actions(),
            vec![MediaAction::PlayPause, MediaAction::Next]
        );
    }

    #[test]
    fn mock_dispatches_media_and_find_phone() {
        let controller = MockDesktopController::default();
        assert!(
            controller
                .handle_event(&WatchEvent::MediaControl(MediaAction::VolumeUp))
                .expect("media")
        );
        assert!(
            controller
                .handle_event(&WatchEvent::FindPhone)
                .expect("find phone")
        );
        assert_eq!(controller.media_actions(), vec![MediaAction::VolumeUp]);
        assert_eq!(controller.find_phone_count(), 1);
    }

    #[test]
    fn mock_ignores_unknown_events() {
        let controller = MockDesktopController::default();
        let event = WatchEvent::Unknown {
            command: 0x55,
            version: 0,
            entries: Vec::new(),
        };
        assert!(!controller.handle_event(&event).expect("unknown"));
        assert!(controller.media_actions().is_empty());
        assert_eq!(controller.find_phone_count(), 0);
    }
}
