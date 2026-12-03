use heapless::String;

use crate::config::MAX_TITLE_LEN;
use crate::error::NodbookError;
use crate::parser::push_sanitized;
use crate::ports::NoteRepository;
use crate::types::Note;

/// Manages note CRUD, auto-title derivation, and word-wrapped pagination.
pub struct NoteManager<R: NoteRepository> {
    repo: R,
}

impl<R: NoteRepository> NoteManager<R> {
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    pub fn init(&mut self, seed_if_empty: bool, now_ms: u32) -> Result<(), NodbookError> {
        let load_res = self.repo.load();
        if self.repo.count() == 0 && seed_if_empty {
            let _ = self.add_plain_text("Welcome to Nodbook!", now_ms);
            let _ = self.add_plain_text("Startup idea: draft the pitch deck", now_ms);
            let _ = self.add_plain_text("Research: update paper reading list", now_ms);
        }
        load_res
    }

    pub fn count(&self) -> usize {
        self.repo.count()
    }

    pub fn get_at(&self, index: usize) -> Option<&Note> {
        self.repo.get_at(index)
    }

    pub fn backend_name(&self) -> &'static str {
        self.repo.backend_name()
    }

    pub fn add_plain_text(&mut self, text: &str, now_ms: u32) -> Result<u32, NodbookError> {
        let title = derive_title(text);
        self.add_note(title.as_str(), text, now_ms)
    }

    pub fn add_note(&mut self, title: &str, body: &str, now_ms: u32) -> Result<u32, NodbookError> {
        let final_title = if title.is_empty() {
            derive_title(body)
        } else {
            let mut s = String::<MAX_TITLE_LEN>::new();
            push_sanitized(&mut s, title, false);
            s
        };
        let id = self.repo.add(final_title.as_str(), body, now_ms)?;
        let _ = self.repo.save();
        Ok(id)
    }

    pub fn delete_at(&mut self, index: usize) -> bool {
        let Some(id) = self.repo.get_at(index).map(|n| n.id) else {
            return false;
        };
        self.delete_by_id(id)
    }

    pub fn delete_by_id(&mut self, id: u32) -> bool {
        if self.repo.remove_by_id(id) {
            let _ = self.repo.save();
            true
        } else {
            false
        }
    }

    pub fn clear_all(&mut self) {
        self.repo.clear();
        let _ = self.repo.save();
    }
}

/// Derives a concise title from the first line of `body`.
pub fn derive_title(body: &str) -> String<MAX_TITLE_LEN> {
    let first_line = body.lines().next().unwrap_or("");
    let mut out = String::<MAX_TITLE_LEN>::new();
    push_sanitized(&mut out, first_line.trim(), false);
    out
}

/// Shared word-wrapping walker so counting and rendering lines stay identical.
fn walk_wrapped_lines<'a, F>(body: &'a str, cols: usize, mut on_line: F) -> usize
where
    F: FnMut(usize, &'a str),
{
    if body.is_empty() || cols == 0 {
        return 0;
    }

    let mut line_count = 0;
    let mut rest = body;

    while !rest.is_empty() {
        if let Some(after_nl) = rest.strip_prefix('\n') {
            on_line(line_count, "");
            line_count += 1;
            rest = after_nl;
            continue;
        }

        let mut split_at = 0;
        let mut chars_seen = 0;
        let mut last_space: Option<usize> = None;
        let mut hit_newline = false;

        for (byte_idx, ch) in rest.char_indices() {
            if ch == '\n' {
                split_at = byte_idx;
                hit_newline = true;
                break;
            }
            if chars_seen == cols {
                split_at = byte_idx;
                break;
            }
            if ch == ' ' {
                last_space = Some(byte_idx);
            }
            chars_seen += 1;
            split_at = byte_idx + ch.len_utf8();
        }

        let next_rest = &rest[split_at..];
        let (emit, advance) = if !hit_newline && !next_rest.is_empty() && !next_rest.starts_with('\n') {
            if let Some(sp) = last_space.filter(|&i| i > 0) {
                (&rest[..sp], sp + 1)
            } else {
                (&rest[..split_at], split_at)
            }
        } else {
            (&rest[..split_at], split_at)
        };

        on_line(line_count, emit);
        line_count += 1;
        rest = &rest[advance..];
        if let Some(after_nl) = rest.strip_prefix('\n') {
            rest = after_nl;
        }
    }

    line_count
}

/// Computes how many wrapped lines `body` occupies for `cols` characters per row.
pub fn compute_wrapped_line_count(body: &str, cols: usize) -> usize {
    walk_wrapped_lines(body, cols, |_, _| {})
}

/// Extracts the wrapped line at `target_index` without heap allocation.
pub fn get_wrapped_line<'a>(body: &'a str, cols: usize, target_index: usize) -> &'a str {
    let mut found = "";
    walk_wrapped_lines(body, cols, |idx, line| {
        if idx == target_index {
            found = line;
        }
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MAX_NOTES;
    use crate::repo::InMemoryNoteRepository;

    #[test]
    fn evicts_oldest_when_full() {
        let mut mgr = NoteManager::new(InMemoryNoteRepository::new());
        for i in 0..(MAX_NOTES + 2) {
            let mut s = String::<32>::new();
            use core::fmt::Write;
            let _ = write!(s, "Note {i}");
            let _ = mgr.add_plain_text(s.as_str(), i as u32);
        }
        assert_eq!(mgr.count(), MAX_NOTES);
        assert_eq!(mgr.get_at(0).map(|n| n.title.as_str()), Some("Note 2"));
    }

    #[test]
    fn wraps_words_and_explicit_newlines() {
        let body = "First line\nSecond line wraps cleanly at twentyone cols";
        assert_eq!(compute_wrapped_line_count(body, 21), 4);
        assert_eq!(get_wrapped_line(body, 21, 0), "First line");
        assert_eq!(get_wrapped_line(body, 21, 1), "Second line wraps");
        assert_eq!(get_wrapped_line(body, 21, 2), "cleanly at twentyone");
        assert_eq!(get_wrapped_line(body, 21, 3), "cols");
    }
}
