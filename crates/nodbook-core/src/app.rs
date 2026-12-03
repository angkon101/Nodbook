use core::fmt::Write;
use heapless::String;

use crate::config::{FRAME_HEARTBEAT_MS, MAX_BODY_LEN, MAX_NOTES, MAX_TITLE_LEN};
use crate::note_manager::{compute_wrapped_line_count, get_wrapped_line, NoteManager};
use crate::parser::parse_ble_message;
use crate::ports::{BleTransport, Clock, DisplaySink, InputSource, Logger, NoteRepository};
use crate::types::{Command, KeyEvent, Screen};

/// Core Nodbook application state machine and UI presenter.
pub struct NodbookApp<D, R, B, I, C, L>
where
    D: DisplaySink,
    R: NoteRepository,
    B: BleTransport,
    I: InputSource,
    C: Clock,
    L: Logger,
{
    pub display: D,
    notes: NoteManager<R>,
    pub ble: B,
    pub input: I,
    pub clock: C,
    pub logger: L,

    screen: Screen,
    selected_index: usize,
    scroll_line: usize,
    dirty: bool,
    last_frame_ms: u32,
}

impl<D, R, B, I, C, L> NodbookApp<D, R, B, I, C, L>
where
    D: DisplaySink,
    R: NoteRepository,
    B: BleTransport,
    I: InputSource,
    C: Clock,
    L: Logger,
{
    pub fn new(display: D, repo: R, ble: B, input: I, clock: C, logger: L) -> Self {
        Self {
            display,
            notes: NoteManager::new(repo),
            ble,
            input,
            clock,
            logger,
            screen: Screen::List,
            selected_index: 0,
            scroll_line: 0,
            dirty: true,
            last_frame_ms: 0,
        }
    }

    pub fn begin(&mut self, ble_name: &str, seed_defaults: bool) {
        let _ = self.display.begin();
        let _ = self.notes.init(seed_defaults, self.clock.millis());
        let _ = self.ble.begin(ble_name);
        self.clamp_selection();
        self.dirty = true;
        self.logger.info("Nodbook ready");
    }

    pub fn current_screen(&self) -> Screen {
        self.screen
    }

    pub fn selected_index(&self) -> usize {
        self.selected_index
    }

    pub fn scroll_line(&self) -> usize {
        self.scroll_line
    }

    pub fn note_count(&self) -> usize {
        self.notes.count()
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        let count = self.notes.count();
        match self.screen {
            Screen::List => match key {
                KeyEvent::Up => self.selected_index = self.selected_index.saturating_sub(1),
                KeyEvent::Down => {
                    if count > 0 && self.selected_index + 1 < count {
                        self.selected_index += 1;
                    }
                }
                KeyEvent::Select => {
                    if count > 0 {
                        self.screen = Screen::Read;
                        self.scroll_line = 0;
                    }
                }
                KeyEvent::Back => {
                    self.screen = Screen::Status;
                }
            },
            Screen::Read => match key {
                KeyEvent::Up => self.scroll_line = self.scroll_line.saturating_sub(1),
                KeyEvent::Down => {
                    if let Some(note) = self.notes.get_at(self.selected_index) {
                        let total = compute_wrapped_line_count(note.body.as_str(), self.display.cols());
                        let max_scroll = total.saturating_sub(self.display.visible_rows());
                        if self.scroll_line < max_scroll {
                            self.scroll_line += 1;
                        }
                    }
                }
                KeyEvent::Select => {
                    if count > 0 {
                        self.screen = Screen::ConfirmDelete;
                    }
                }
                KeyEvent::Back => {
                    self.screen = Screen::List;
                }
            },
            Screen::ConfirmDelete => match key {
                KeyEvent::Select => {
                    self.notes.delete_at(self.selected_index);
                    self.screen = Screen::List;
                    self.scroll_line = 0;
                    self.clamp_selection();
                    self.logger.info("Note deleted");
                }
                KeyEvent::Back => {
                    self.screen = Screen::Read;
                }
                KeyEvent::Up | KeyEvent::Down => {}
            },
            Screen::Status => {
                if matches!(key, KeyEvent::Back | KeyEvent::Select) {
                    self.screen = Screen::List;
                }
            }
        }
        self.dirty = true;
    }

    pub fn ingest_message(&mut self, raw_msg: &str) {
        let Ok(cmd) = parse_ble_message(raw_msg) else {
            return;
        };

        let now = self.clock.millis();
        match cmd {
            Command::AddNote { title, body } => {
                if let Ok(id) = self.notes.add_note(title.as_str(), body.as_str(), now) {
                    let mut log_msg = String::<48>::new();
                    let _ = write!(log_msg, "Note #{id} added");
                    self.logger.info(log_msg.as_str());

                    let mut ack = String::<24>::new();
                    let _ = write!(ack, "OK:{id}");
                    let _ = self.ble.send_line(ack.as_str());
                    self.dirty = true;
                }
            }
            Command::DeleteNote(id) => {
                if self.notes.delete_by_id(id) {
                    self.clamp_selection();
                    let _ = self.ble.send_line("OK:DELETED");
                    self.logger.info("Note deleted via cmd");
                    self.dirty = true;
                } else {
                    let _ = self.ble.send_line("ERR:NOT_FOUND");
                }
            }
            Command::ClearNotes => {
                self.notes.clear_all();
                self.clamp_selection();
                let _ = self.ble.send_line("OK:CLEARED");
                self.logger.info("All notes cleared");
                self.dirty = true;
            }
            Command::ListNotes => {
                self.send_note_list_over_ble();
            }
            Command::Ping => {
                let mut pong = String::<24>::new();
                let _ = write!(pong, "PONG:{}", self.notes.count());
                let _ = self.ble.send_line(pong.as_str());
            }
        }
    }

    /// Executes one non-blocking event-loop tick: polls input, BLE, and renders/flushes.
    /// Returns `true` if a display frame was flushed on this tick.
    pub fn tick(&mut self) -> bool {
        while let Some(key) = self.input.poll_key() {
            self.handle_key(key);
        }

        let mut ble_buf = [0u8; MAX_BODY_LEN];
        if let Some(msg) = self.ble.poll_rx(&mut ble_buf) {
            let mut copy = String::<MAX_BODY_LEN>::new();
            let _ = copy.push_str(msg);
            self.ingest_message(copy.as_str());
        }

        let now = self.clock.millis();
        let heartbeat_due = now.wrapping_sub(self.last_frame_ms) >= FRAME_HEARTBEAT_MS;
        if self.dirty || heartbeat_due {
            if self.dirty {
                self.render();
                self.dirty = false;
            }
            let _ = self.display.flush(true);
            self.last_frame_ms = now;
            return true;
        }
        false
    }

    fn clamp_selection(&mut self) {
        let count = self.notes.count();
        if count == 0 {
            self.selected_index = 0;
            self.scroll_line = 0;
            if matches!(self.screen, Screen::Read | Screen::ConfirmDelete) {
                self.screen = Screen::List;
            }
        } else if self.selected_index >= count {
            self.selected_index = count - 1;
        }
    }

    fn send_note_list_over_ble(&mut self) {
        let mut line = String::<64>::new();
        let _ = write!(line, "COUNT:{}", self.notes.count());
        let _ = self.ble.send_line(line.as_str());

        for i in 0..self.notes.count() {
            if let Some(note) = self.notes.get_at(i) {
                line.clear();
                let _ = write!(line, "ITEM:{}|{}", note.id, note.title);
                let _ = self.ble.send_line(line.as_str());
            }
        }
    }

    fn render(&mut self) {
        self.display.clear();
        match self.screen {
            Screen::List => self.render_list_screen(),
            Screen::Read => self.render_read_screen(),
            Screen::ConfirmDelete => self.render_confirm_delete_screen(),
            Screen::Status => self.render_status_screen(),
        }
    }

    fn render_list_screen(&mut self) {
        let mut header = String::<32>::new();
        let ble_tag = if self.ble.is_connected() { " BLE" } else { "" };
        let _ = write!(header, "Nodbook ({}){}", self.notes.count(), ble_tag);
        self.display.draw_header(header.as_str());

        let count = self.notes.count();
        if count == 0 {
            self.display.draw_line(0, "No notes yet.", false);
            self.display.draw_line(1, "Send text via BLE.", false);
            self.display.draw_line(3, "BACK: Device Status", false);
            return;
        }

        let visible = self.display.visible_rows();
        let max_top = count.saturating_sub(visible);
        let top = self.selected_index.saturating_sub(2).min(max_top);
        let cols = self.display.cols();

        let mut line = String::<{ MAX_TITLE_LEN + 4 }>::new();
        for row in 0..visible {
            let idx = top + row;
            let Some(note) = self.notes.get_at(idx) else {
                break;
            };
            let is_sel = idx == self.selected_index;
            line.clear();
            let _ = line.push(if is_sel { '>' } else { ' ' });
            for ch in note.title.chars().take(cols.saturating_sub(1)) {
                let _ = line.push(ch);
            }
            self.display.draw_line(row, line.as_str(), is_sel);
        }
    }

    fn render_read_screen(&mut self) {
        let mut header = String::<32>::new();
        let _ = write!(
            header,
            "Note {}/{}",
            self.selected_index + 1,
            self.notes.count()
        );
        self.display.draw_header(header.as_str());

        let Some(note) = self.notes.get_at(self.selected_index) else {
            self.display.draw_line(0, "(Missing note)", false);
            return;
        };

        let visible = self.display.visible_rows();
        let cols = self.display.cols();
        let body = note.body.as_str();
        let total = compute_wrapped_line_count(body, cols);

        for row in 0..visible {
            let li = self.scroll_line + row;
            if li >= total {
                break;
            }
            let text = get_wrapped_line(body, cols, li);
            self.display.draw_line(row, text, false);
        }
    }

    fn render_confirm_delete_screen(&mut self) {
        self.display.draw_header("Delete Note?");
        if let Some(note) = self.notes.get_at(self.selected_index) {
            let mut preview = String::<32>::new();
            let _ = preview.push('"');
            for ch in note
                .title
                .chars()
                .take(self.display.cols().saturating_sub(2))
            {
                let _ = preview.push(ch);
            }
            let _ = preview.push('"');
            self.display.draw_line(0, preview.as_str(), false);
        }
        self.display.draw_line(2, "SELECT: Delete", false);
        self.display.draw_line(3, "BACK:   Cancel", false);
    }

    fn render_status_screen(&mut self) {
        self.display.draw_header("Device Status");
        let mut line = String::<32>::new();
        let _ = write!(
            line,
            "BLE:   {}",
            if self.ble.is_connected() {
                "Connected"
            } else {
                "Advertising"
            }
        );
        self.display.draw_line(0, line.as_str(), false);

        line.clear();
        let _ = write!(line, "Notes: {}/{}", self.notes.count(), MAX_NOTES);
        self.display.draw_line(1, line.as_str(), false);

        line.clear();
        let _ = write!(line, "Store: {}", self.notes.backend_name());
        self.display.draw_line(2, line.as_str(), false);

        line.clear();
        let _ = write!(line, "Up:    {}s", self.clock.millis() / 1000);
        self.display.draw_line(3, line.as_str(), false);

        self.display.draw_line(4, "BACK: Return", false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framebuffer::PageFramebuffer128x64;
    use crate::repo::InMemoryNoteRepository;
    use heapless::Vec;

    #[derive(Default)]
    struct MockBle {
        connected: bool,
        rx: Option<String<MAX_BODY_LEN>>,
        tx: Vec<String<64>, 16>,
    }

    impl BleTransport for MockBle {
        fn begin(&mut self, _device_name: &str) -> Result<(), crate::NodbookError> {
            Ok(())
        }
        fn poll_rx<'a>(&mut self, buf: &'a mut [u8]) -> Option<&'a str> {
            let msg = self.rx.take()?;
            let bytes = msg.as_bytes();
            let n = bytes.len().min(buf.len());
            buf[..n].copy_from_slice(&bytes[..n]);
            core::str::from_utf8(&buf[..n]).ok()
        }
        fn send_line(&mut self, line: &str) -> Result<(), crate::NodbookError> {
            let mut s = String::<64>::new();
            let _ = s.push_str(line);
            let _ = self.tx.push(s);
            Ok(())
        }
        fn is_connected(&self) -> bool {
            self.connected
        }
    }

    #[derive(Default)]
    struct MockInput {
        keys: Vec<KeyEvent, 8>,
    }

    impl InputSource for MockInput {
        fn poll_key(&mut self) -> Option<KeyEvent> {
            if self.keys.is_empty() {
                None
            } else {
                Some(self.keys.remove(0))
            }
        }
    }

    #[derive(Default)]
    struct FakeClock(u32);
    impl Clock for FakeClock {
        fn millis(&self) -> u32 {
            self.0
        }
    }

    #[derive(Default)]
    struct NullLogger;
    impl Logger for NullLogger {
        fn info(&mut self, _msg: &str) {}
    }

    #[test]
    fn navigation_delete_and_ble_flow() {
        let mut app = NodbookApp::new(
            PageFramebuffer128x64::new(),
            InMemoryNoteRepository::new(),
            MockBle::default(),
            MockInput::default(),
            FakeClock(1000),
            NullLogger,
        );
        app.begin("Nodbook", true);
        assert!(app.tick());
        assert_eq!(app.note_count(), 3);
        assert_eq!(app.current_screen(), Screen::List);

        let _ = app.input.keys.push(KeyEvent::Down);
        let _ = app.input.keys.push(KeyEvent::Select);
        assert!(app.tick());
        assert_eq!(app.selected_index(), 1);
        assert_eq!(app.current_screen(), Screen::Read);

        let _ = app.input.keys.push(KeyEvent::Select);
        let _ = app.input.keys.push(KeyEvent::Select);
        assert!(app.tick());
        assert_eq!(app.current_screen(), Screen::List);
        assert_eq!(app.note_count(), 2);

        let mut rx = String::new();
        let _ = rx.push_str("NOTE:Coffee|Filter roast");
        app.ble.rx = Some(rx);
        assert!(app.tick());
        assert_eq!(app.note_count(), 3);
        assert_eq!(app.ble.tx.last().map(|s| s.as_str()), Some("OK:4"));
    }
}
