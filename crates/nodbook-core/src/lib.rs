#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]

pub mod app;
pub mod config;
pub mod error;
pub mod framebuffer;
pub mod note_manager;
pub mod parser;
pub mod ports;
pub mod repo;
pub mod types;

pub use app::NodbookApp;
pub use error::NodbookError;
pub use framebuffer::PageFramebuffer128x64;
pub use note_manager::{compute_wrapped_line_count, get_wrapped_line, NoteManager};
pub use parser::{parse_ble_message, parse_key_name, parse_serial_line};
pub use ports::{BleTransport, Clock, DisplaySink, InputSource, Logger, NoteRepository};
pub use repo::{decode_snapshot, encode_snapshot, InMemoryNoteRepository};
pub use types::{Command, KeyEvent, Note, Screen, SerialCommand};
