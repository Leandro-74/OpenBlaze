//! Fallback controller for unsupported operating systems.

use crate::desktop::{DesktopController, unsupported_action};
use crate::error::{Error, Result};
use crate::protocol::MediaAction;

/// Controller used when the operating system has no desktop integration.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnsupportedDesktopController;

fn unsupported() -> Error {
    Error::Protocol("desktop control is not supported on this platform".to_string())
}

impl DesktopController for UnsupportedDesktopController {
    fn handle_media(&self, action: MediaAction) -> Result<()> {
        Err(unsupported_action(&action))
    }

    fn handle_find_phone(&self) -> Result<()> {
        Err(unsupported())
    }
}
