//! Windows desktop control through `user32`.

use crate::desktop::{DesktopController, unsupported_action};
use crate::error::{Error, Result};
use crate::protocol::MediaAction;

const KEYEVENTF_KEYUP: u32 = 0x0002;
const MB_ICONASTERISK: u32 = 0x0040;

const VK_MEDIA_NEXT_TRACK: u8 = 0xB0;
const VK_MEDIA_PREV_TRACK: u8 = 0xB1;
const VK_MEDIA_PLAY_PAUSE: u8 = 0xB3;
const VK_VOLUME_DOWN: u8 = 0xAE;
const VK_VOLUME_UP: u8 = 0xAF;

#[link(name = "user32")]
unsafe extern "system" {
    fn keybd_event(key: u8, scan: u8, flags: u32, extra_info: usize);
    #[link_name = "MessageBeep"]
    fn message_beep(beep_type: u32) -> i32;
}

/// Windows desktop controller.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsDesktopController;

impl DesktopController for WindowsDesktopController {
    fn handle_media(&self, action: MediaAction) -> Result<()> {
        let key = match action {
            MediaAction::PlayPause => VK_MEDIA_PLAY_PAUSE,
            MediaAction::Next => VK_MEDIA_NEXT_TRACK,
            MediaAction::Previous => VK_MEDIA_PREV_TRACK,
            MediaAction::VolumeUp => VK_VOLUME_UP,
            MediaAction::VolumeDown => VK_VOLUME_DOWN,
            MediaAction::Unknown(_) => return Err(unsupported_action(&action)),
        };

        // SAFETY: keybd_event accepts virtual-key codes and flags as plain
        // values. The call does not retain pointers.
        unsafe {
            keybd_event(key, 0, 0, 0);
            keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
        }
        Ok(())
    }

    fn handle_find_phone(&self) -> Result<()> {
        // SAFETY: MessageBeep takes a plain system sound identifier.
        let result = unsafe { message_beep(MB_ICONASTERISK) };
        if result == 0 {
            return Err(Error::Protocol(
                "MessageBeep failed to play the alert".to_string(),
            ));
        }
        Ok(())
    }
}
