use core::fmt;

/// Domain and codec errors across `nodbook-core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodbookError {
    /// Received empty or whitespace-only input.
    EmptyInput,
    /// Note ID or index could not be found.
    NotFound,
    /// Incoming command could not be parsed.
    InvalidCommand,
    /// Snapshot binary header, version, or checksum failed validation.
    CorruptSnapshot,
    /// Output buffer too small for serialized data.
    BufferTooSmall,
    /// Underlying storage or transport I/O failure.
    IoError,
}

impl fmt::Display for NodbookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => f.write_str("input is empty"),
            Self::NotFound => f.write_str("note not found"),
            Self::InvalidCommand => f.write_str("invalid command"),
            Self::CorruptSnapshot => f.write_str("corrupt storage snapshot"),
            Self::BufferTooSmall => f.write_str("buffer too small"),
            Self::IoError => f.write_str("hardware I/O error"),
        }
    }
}
