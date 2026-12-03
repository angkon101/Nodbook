use core::convert::Infallible;

use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::Text,
};

use crate::config::{
    DISPLAY_COLS, DISPLAY_HEIGHT, DISPLAY_VISIBLE_ROWS, DISPLAY_WIDTH, FRAME_BYTES, FRAME_LINE_LEN,
};
use crate::error::NodbookError;
use crate::ports::DisplaySink;

const HEX_CHARS: &[u8; 16] = b"0123456789abcdef";

/// Pure `#![no_std]` 128x64 page-major monochrome framebuffer compatible with
/// both `embedded-graphics` drivers (`ssd1306`) and `tools/sim_server.py`.
pub struct PageFramebuffer128x64 {
    buf: [u8; FRAME_BYTES],
}

impl Default for PageFramebuffer128x64 {
    fn default() -> Self {
        Self::new()
    }
}

impl PageFramebuffer128x64 {
    pub const fn new() -> Self {
        Self {
            buf: [0u8; FRAME_BYTES],
        }
    }

    /// Raw 1,024-byte page-major monochrome buffer (`8 pages x 128 cols`).
    pub fn as_bytes(&self) -> &[u8; FRAME_BYTES] {
        &self.buf
    }

    /// Encodes `FRAME:<2048 hex chars>\n` into `out` with zero allocation.
    pub fn write_hex_frame(&self, out: &mut [u8; FRAME_LINE_LEN]) {
        out[..6].copy_from_slice(b"FRAME:");
        for (i, &byte) in self.buf.iter().enumerate() {
            out[6 + 2 * i] = HEX_CHARS[usize::from(byte >> 4)];
            out[6 + 2 * i + 1] = HEX_CHARS[usize::from(byte & 0x0F)];
        }
        out[FRAME_LINE_LEN - 1] = b'\n';
    }

    #[inline]
    fn set_pixel(&mut self, x: i32, y: i32, on: bool) {
        if x < 0 || y < 0 || x >= DISPLAY_WIDTH as i32 || y >= DISPLAY_HEIGHT as i32 {
            return;
        }
        let ux = x as usize;
        let uy = y as usize;
        let offset = (uy >> 3) * DISPLAY_WIDTH + ux;
        let mask = 1u8 << (uy & 7);
        if on {
            self.buf[offset] |= mask;
        } else {
            self.buf[offset] &= !mask;
        }
    }
}

impl OriginDimensions for PageFramebuffer128x64 {
    fn size(&self) -> Size {
        Size::new(DISPLAY_WIDTH as u32, DISPLAY_HEIGHT as u32)
    }
}

impl DrawTarget for PageFramebuffer128x64 {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, color) in pixels {
            self.set_pixel(point.x, point.y, color.is_on());
        }
        Ok(())
    }
}

impl DisplaySink for PageFramebuffer128x64 {
    fn begin(&mut self) -> Result<(), NodbookError> {
        self.clear();
        Ok(())
    }

    fn clear(&mut self) {
        self.buf.fill(0);
    }

    fn draw_header(&mut self, text: &str) {
        let _ = Rectangle::new(Point::new(0, 0), Size::new(DISPLAY_WIDTH as u32, 11))
            .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
            .draw(self);
        let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::Off);
        let _ = Text::new(text, Point::new(2, 9), style).draw(self);
    }

    fn draw_line(&mut self, row: usize, text: &str, _selected: bool) {
        if row >= DISPLAY_VISIBLE_ROWS {
            return;
        }
        let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
        let y = 22 + (row as i32) * 10;
        let _ = Text::new(text, Point::new(0, y), style).draw(self);
    }

    fn flush(&mut self, _force_stream: bool) -> Result<(), NodbookError> {
        Ok(())
    }

    fn cols(&self) -> usize {
        DISPLAY_COLS
    }

    fn visible_rows(&self) -> usize {
        DISPLAY_VISIBLE_ROWS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_exact_hex_frame_length_and_header_pixels() {
        let mut fb = PageFramebuffer128x64::new();
        fb.draw_header("Nodbook (3)");
        fb.draw_line(0, ">Welcome", true);

        let mut line = [0u8; FRAME_LINE_LEN];
        fb.write_hex_frame(&mut line);

        assert!(line.starts_with(b"FRAME:"));
        assert_eq!(line[FRAME_LINE_LEN - 1], b'\n');
        assert_eq!(line.len(), 6 + 2048 + 1);
        // Header row 0..11 is inverted white with dark text, so non-zero bytes exist in page 0.
        assert!(fb.as_bytes()[..128].iter().any(|&b| b != 0));
    }
}
