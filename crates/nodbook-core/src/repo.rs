use heapless::{String, Vec};

use crate::config::{MAX_BODY_LEN, MAX_NOTES, MAX_TITLE_LEN};
use crate::error::NodbookError;
use crate::parser::push_sanitized;
use crate::ports::NoteRepository;
use crate::types::Note;

const SNAPSHOT_MAGIC: [u8; 4] = *b"NOD1";
const SNAPSHOT_VERSION: u8 = 1;

/// Fixed-capacity in-memory repository (zero heap allocation).
#[derive(Debug, Clone)]
pub struct InMemoryNoteRepository {
    notes: Vec<Note, MAX_NOTES>,
    next_id: u32,
}

impl Default for InMemoryNoteRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryNoteRepository {
    /// Creates an empty note repository starting IDs at 1.
    pub const fn new() -> Self {
        Self {
            notes: Vec::new(),
            next_id: 1,
        }
    }

    pub fn next_id(&self) -> u32 {
        self.next_id
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn restore(&mut self, notes: &[Note], next_id: u32) {
        self.notes.clear();
        for note in notes.iter().take(MAX_NOTES) {
            let _ = self.notes.push(note.clone());
        }
        self.next_id = next_id.max(1);
    }
}

impl NoteRepository for InMemoryNoteRepository {
    fn load(&mut self) -> Result<(), NodbookError> {
        Ok(())
    }

    fn save(&mut self) -> Result<(), NodbookError> {
        Ok(())
    }

    fn count(&self) -> usize {
        self.notes.len()
    }

    fn get_at(&self, index: usize) -> Option<&Note> {
        self.notes.get(index)
    }

    fn add(&mut self, title: &str, body: &str, timestamp_ms: u32) -> Result<u32, NodbookError> {
        if body.is_empty() {
            return Err(NodbookError::EmptyInput);
        }
        if self.notes.is_full() {
            self.notes.remove(0);
        }

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1).max(1);

        let mut note_title = String::<MAX_TITLE_LEN>::new();
        push_sanitized(&mut note_title, title, false);

        let mut note_body = String::<MAX_BODY_LEN>::new();
        push_sanitized(&mut note_body, body, true);

        let note = Note {
            id,
            updated_at_ms: timestamp_ms,
            title: note_title,
            body: note_body,
        };
        let _ = self.notes.push(note);
        Ok(id)
    }

    fn remove_by_id(&mut self, id: u32) -> bool {
        if let Some(pos) = self.notes.iter().position(|n| n.id == id) {
            self.notes.remove(pos);
            true
        } else {
            false
        }
    }

    fn clear(&mut self) {
        self.notes.clear();
    }

    fn backend_name(&self) -> &'static str {
        "RAM"
    }
}

fn fnv1a_32(data: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for &b in data {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

struct ByteWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> ByteWriter<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), NodbookError> {
        let end = self.pos + bytes.len();
        if end > self.buf.len() {
            return Err(NodbookError::BufferTooSmall);
        }
        self.buf[self.pos..end].copy_from_slice(bytes);
        self.pos = end;
        Ok(())
    }

    fn write_u16(&mut self, v: u16) -> Result<(), NodbookError> {
        self.write_bytes(&v.to_le_bytes())
    }

    fn write_u32(&mut self, v: u32) -> Result<(), NodbookError> {
        self.write_bytes(&v.to_le_bytes())
    }
}

struct ByteReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], NodbookError> {
        let end = self.pos + len;
        if end > self.buf.len() {
            return Err(NodbookError::CorruptSnapshot);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u16(&mut self) -> Result<u16, NodbookError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, NodbookError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// Encodes repository state into a compact checksummed `NOD1` binary snapshot.
pub fn encode_snapshot(repo: &InMemoryNoteRepository, out: &mut [u8]) -> Result<usize, NodbookError> {
    let mut w = ByteWriter::new(out);
    w.write_bytes(&SNAPSHOT_MAGIC)?;
    w.write_bytes(&[SNAPSHOT_VERSION])?;
    w.write_bytes(&[repo.notes().len() as u8])?;
    w.write_u32(repo.next_id())?;
    let crc_offset = w.pos;
    w.write_u32(0)?; // placeholder for checksum

    for note in repo.notes() {
        w.write_u32(note.id)?;
        w.write_u32(note.updated_at_ms)?;
        let title_bytes = note.title.as_bytes();
        let body_bytes = note.body.as_bytes();
        w.write_u16(title_bytes.len() as u16)?;
        w.write_bytes(title_bytes)?;
        w.write_u16(body_bytes.len() as u16)?;
        w.write_bytes(body_bytes)?;
    }

    let total_len = w.pos;
    let payload_crc = fnv1a_32(&out[crc_offset + 4..total_len]);
    out[crc_offset..crc_offset + 4].copy_from_slice(&payload_crc.to_le_bytes());
    Ok(total_len)
}

/// Decodes and validates a `NOD1` binary snapshot into `repo`.
pub fn decode_snapshot(data: &[u8], repo: &mut InMemoryNoteRepository) -> Result<(), NodbookError> {
    let mut r = ByteReader::new(data);
    if r.read_bytes(4)? != SNAPSHOT_MAGIC {
        return Err(NodbookError::CorruptSnapshot);
    }
    let version = r.read_bytes(1)?[0];
    if version != SNAPSHOT_VERSION {
        return Err(NodbookError::CorruptSnapshot);
    }
    let count = usize::from(r.read_bytes(1)?[0]);
    if count > MAX_NOTES {
        return Err(NodbookError::CorruptSnapshot);
    }
    let next_id = r.read_u32()?;
    let expected_crc = r.read_u32()?;
    let payload_start = r.pos;

    let mut parsed_notes: Vec<Note, MAX_NOTES> = Vec::new();
    for _ in 0..count {
        let id = r.read_u32()?;
        let updated_at_ms = r.read_u32()?;
        let title_len = usize::from(r.read_u16()?);
        let title_raw = core::str::from_utf8(r.read_bytes(title_len)?)
            .map_err(|_| NodbookError::CorruptSnapshot)?;
        let body_len = usize::from(r.read_u16()?);
        let body_raw = core::str::from_utf8(r.read_bytes(body_len)?)
            .map_err(|_| NodbookError::CorruptSnapshot)?;

        let mut title = String::<MAX_TITLE_LEN>::new();
        push_sanitized(&mut title, title_raw, false);
        let mut body = String::<MAX_BODY_LEN>::new();
        push_sanitized(&mut body, body_raw, true);

        let _ = parsed_notes.push(Note {
            id,
            updated_at_ms,
            title,
            body,
        });
    }

    let actual_crc = fnv1a_32(&data[payload_start..r.pos]);
    if actual_crc != expected_crc {
        return Err(NodbookError::CorruptSnapshot);
    }

    repo.restore(&parsed_notes, next_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_round_trip_and_tamper_detection() {
        let mut repo = InMemoryNoteRepository::new();
        let _ = repo.add("Title 1", "Body 1", 10);
        let _ = repo.add("Title 2", "Body 2", 20);

        let mut buf = [0u8; 4096];
        let len = encode_snapshot(&repo, &mut buf).expect("encode");

        let mut restored = InMemoryNoteRepository::new();
        decode_snapshot(&buf[..len], &mut restored).expect("decode");
        assert_eq!(restored.count(), 2);
        assert_eq!(restored.next_id(), repo.next_id());
        assert_eq!(restored.get_at(1).map(|n| n.title.as_str()), Some("Title 2"));

        // Corrupt a payload byte -> must reject
        buf[len - 1] ^= 0xFF;
        assert_eq!(
            decode_snapshot(&buf[..len], &mut restored),
            Err(NodbookError::CorruptSnapshot)
        );
    }
}
