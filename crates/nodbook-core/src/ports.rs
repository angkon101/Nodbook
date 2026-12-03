use crate::error::NodbookError;
use crate::types::{KeyEvent, Note};

/// Display abstraction implemented by virtual framebuffer and physical OLED adapters.
pub trait DisplaySink {
    fn begin(&mut self) -> Result<(), NodbookError>;
    fn clear(&mut self);
    fn draw_header(&mut self, text: &str);
    fn draw_line(&mut self, row: usize, text: &str, selected: bool);
    fn flush(&mut self, force_stream: bool) -> Result<(), NodbookError>;
    fn cols(&self) -> usize;
    fn visible_rows(&self) -> usize;
}

/// Persistence port for notes (RAM on host tests, NVMC/LittleFS on MCU).
pub trait NoteRepository {
    fn load(&mut self) -> Result<(), NodbookError>;
    fn save(&mut self) -> Result<(), NodbookError>;
    fn count(&self) -> usize;
    fn get_at(&self, index: usize) -> Option<&Note>;
    fn add(&mut self, title: &str, body: &str, timestamp_ms: u32) -> Result<u32, NodbookError>;
    fn remove_by_id(&mut self, id: u32) -> bool;
    fn clear(&mut self);
    fn backend_name(&self) -> &'static str;
}

/// BLE UART (NUS) transport abstraction.
pub trait BleTransport {
    fn begin(&mut self, device_name: &str) -> Result<(), NodbookError>;
    fn poll_rx<'a>(&mut self, buf: &'a mut [u8]) -> Option<&'a str>;
    fn send_line(&mut self, line: &str) -> Result<(), NodbookError>;
    fn is_connected(&self) -> bool;
}

/// Button / Serial key input source.
pub trait InputSource {
    fn poll_key(&mut self) -> Option<KeyEvent>;
}

/// Monotonic millisecond clock port.
pub trait Clock {
    fn millis(&self) -> u32;
}

/// Structured diagnostic logger port.
pub trait Logger {
    fn info(&mut self, msg: &str);
}
