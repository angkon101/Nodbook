/// Maximum stored notes in bounded memory / flash snapshot.
pub const MAX_NOTES: usize = 32;
/// Maximum UTF-8 bytes in a note title.
pub const MAX_TITLE_LEN: usize = 32;
/// Maximum UTF-8 bytes in a note body.
pub const MAX_BODY_LEN: usize = 384;

/// OLED width in pixels.
pub const DISPLAY_WIDTH: usize = 128;
/// OLED height in pixels.
pub const DISPLAY_HEIGHT: usize = 64;
/// Visible character columns using 6x10 font.
pub const DISPLAY_COLS: usize = 21;
/// Visible text rows below the header bar.
pub const DISPLAY_VISIBLE_ROWS: usize = 5;
/// Monochrome framebuffer byte size (128 * 64 / 8).
pub const FRAME_BYTES: usize = (DISPLAY_WIDTH * DISPLAY_HEIGHT) / 8;
/// Full `FRAME:<2048 hex chars>\n` serial line byte length.
pub const FRAME_LINE_LEN: usize = 6 + (FRAME_BYTES * 2) + 1;

/// Periodic framebuffer heartbeat interval for newly opened browser viewers.
pub const FRAME_HEARTBEAT_MS: u32 = 1000;
/// LED blink cadence in milliseconds.
pub const BLINK_INTERVAL_MS: u32 = 500;
