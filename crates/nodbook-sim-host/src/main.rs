#![deny(clippy::unwrap_used)]

use std::collections::VecDeque;
use std::io::{self, BufRead, Write};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use nodbook_core::config::FRAME_LINE_LEN;
use nodbook_core::{
    parse_serial_line, BleTransport, Clock, DisplaySink, InputSource, KeyEvent, Logger,
    NodbookApp, NodbookError, PageFramebuffer128x64, SerialCommand,
};
use nodbook_core::repo::InMemoryNoteRepository;

struct StdoutDisplay {
    fb: PageFramebuffer128x64,
}

impl StdoutDisplay {
    fn new() -> Self {
        Self {
            fb: PageFramebuffer128x64::new(),
        }
    }
}

impl DisplaySink for StdoutDisplay {
    fn begin(&mut self) -> Result<(), NodbookError> {
        self.fb.begin()
    }
    fn clear(&mut self) {
        self.fb.clear();
    }
    fn draw_header(&mut self, text: &str) {
        self.fb.draw_header(text);
    }
    fn draw_line(&mut self, row: usize, text: &str, selected: bool) {
        self.fb.draw_line(row, text, selected);
    }
    fn flush(&mut self, force_stream: bool) -> Result<(), NodbookError> {
        if !force_stream {
            return Ok(());
        }
        let mut line = [0u8; FRAME_LINE_LEN];
        self.fb.write_hex_frame(&mut line);
        let mut out = io::stdout().lock();
        out.write_all(&line).map_err(|_| NodbookError::IoError)?;
        out.flush().map_err(|_| NodbookError::IoError)
    }
    fn cols(&self) -> usize {
        self.fb.cols()
    }
    fn visible_rows(&self) -> usize {
        self.fb.visible_rows()
    }
}

#[derive(Default)]
struct HostBleBridge {
    rx_queue: VecDeque<String>,
}

impl BleTransport for HostBleBridge {
    fn begin(&mut self, _device_name: &str) -> Result<(), NodbookError> {
        Ok(())
    }

    fn poll_rx<'a>(&mut self, buf: &'a mut [u8]) -> Option<&'a str> {
        let msg = self.rx_queue.pop_front()?;
        let bytes = msg.as_bytes();
        let n = bytes.len().min(buf.len());
        buf[..n].copy_from_slice(&bytes[..n]);
        std::str::from_utf8(&buf[..n]).ok()
    }

    fn send_line(&mut self, line: &str) -> Result<(), NodbookError> {
        println!("[BLE TX] {line}");
        Ok(())
    }

    fn is_connected(&self) -> bool {
        false
    }
}

struct HostInput {
    rx: Receiver<String>,
    keys: VecDeque<KeyEvent>,
    ble_out: VecDeque<String>,
    eof: bool,
}

impl HostInput {
    fn new(rx: Receiver<String>) -> Self {
        Self {
            rx,
            keys: VecDeque::new(),
            ble_out: VecDeque::new(),
            eof: false,
        }
    }

    fn drain_stdin(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(line) => {
                    if let Some(cmd) = parse_serial_line(&line) {
                        match cmd {
                            SerialCommand::Key(k) => self.keys.push_back(k),
                            SerialCommand::SimBle(payload) => {
                                self.ble_out.push_back(payload.to_string());
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.eof = true;
                    break;
                }
            }
        }
    }
}

impl InputSource for HostInput {
    fn poll_key(&mut self) -> Option<KeyEvent> {
        self.drain_stdin();
        self.keys.pop_front()
    }
}

struct HostClock {
    start: Instant,
}

impl HostClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clock for HostClock {
    fn millis(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }
}

struct StdoutLogger;

impl Logger for StdoutLogger {
    fn info(&mut self, msg: &str) {
        println!("[INFO] {msg}");
    }
}

fn main() {
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            match line {
                Ok(text) => {
                    if tx.send(text).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    let mut app = NodbookApp::new(
        StdoutDisplay::new(),
        InMemoryNoteRepository::new(),
        HostBleBridge::default(),
        HostInput::new(rx),
        HostClock::new(),
        StdoutLogger,
    );

    app.begin("Nodbook-Host", true);

    loop {
        while let Some(msg) = app.input.ble_out.pop_front() {
            app.ble.rx_queue.push_back(msg);
        }
        app.tick();
        if app.input.eof {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nodbook_core::Screen;

    #[test]
    fn host_bridge_processes_serial_keys_and_simble() {
        let (tx, rx) = mpsc::channel();
        let mut app = NodbookApp::new(
            StdoutDisplay::new(),
            InMemoryNoteRepository::new(),
            HostBleBridge::default(),
            HostInput::new(rx),
            HostClock::new(),
            StdoutLogger,
        );
        app.begin("Nodbook-Host", true);

        tx.send("KEY:DOWN".to_string()).expect("send key");
        tx.send("KEY:SELECT".to_string()).expect("send select");
        tx.send("SIMBLE:Rust host test".to_string()).expect("send ble");

        app.tick();
        while let Some(msg) = app.input.ble_out.pop_front() {
            app.ble.rx_queue.push_back(msg);
        }
        app.tick();

        assert_eq!(app.current_screen(), Screen::Read);
        assert_eq!(app.selected_index(), 1);
        assert_eq!(app.note_count(), 4);
    }
}
