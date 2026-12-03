use heapless::String;

use crate::config::{MAX_BODY_LEN, MAX_TITLE_LEN};

/// Physical or virtual navigation buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    Up,
    Down,
    Select,
    Back,
}

/// Active UI screen on the 128x64 display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    List,
    Read,
    ConfirmDelete,
    Status,
}

/// Bounded note entity stored on device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: u32,
    pub updated_at_ms: u32,
    pub title: String<MAX_TITLE_LEN>,
    pub body: String<MAX_BODY_LEN>,
}

/// Parsed command received over BLE NUS or `SIMBLE:` serial injection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    AddNote {
        title: String<MAX_TITLE_LEN>,
        body: String<MAX_BODY_LEN>,
    },
    DeleteNote(u32),
    ClearNotes,
    ListNotes,
    Ping,
}

/// Line-delimited host command received over USB Serial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerialCommand {
    Key(KeyEvent),
    SimBle(String<MAX_BODY_LEN>),
}
