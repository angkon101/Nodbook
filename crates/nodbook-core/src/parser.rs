use heapless::String;

use crate::config::{MAX_BODY_LEN, MAX_TITLE_LEN};
use crate::error::NodbookError;
use crate::types::{Command, KeyEvent, SerialCommand};

/// Copies sanitized UTF-8 characters into a bounded `heapless::String`,
/// preserving `\n` when `allow_newlines` is true and stripping control chars.
pub(crate) fn push_sanitized<const N: usize>(out: &mut String<N>, src: &str, allow_newlines: bool) {
    for ch in src.chars() {
        if ch.is_control() && !(allow_newlines && ch == '\n') {
            continue;
        }
        if out.push(ch).is_err() {
            break;
        }
    }
}

/// Parses a button name (`UP`, `DOWN`, `SELECT`, `BACK`).
pub fn parse_key_name(name: &str) -> Option<KeyEvent> {
    match name.trim() {
        "UP" => Some(KeyEvent::Up),
        "DOWN" => Some(KeyEvent::Down),
        "SELECT" => Some(KeyEvent::Select),
        "BACK" => Some(KeyEvent::Back),
        _ => None,
    }
}

/// Parses a line-delimited USB Serial command (`KEY:...` or `SIMBLE:...`).
pub fn parse_serial_line(raw: &str) -> Option<SerialCommand> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(key_name) = trimmed.strip_prefix("KEY:") {
        return parse_key_name(key_name).map(SerialCommand::Key);
    }

    if let Some(payload) = trimmed.strip_prefix("SIMBLE:") {
        let cleaned = payload.trim();
        if cleaned.is_empty() {
            return None;
        }
        let mut msg = String::<MAX_BODY_LEN>::new();
        push_sanitized(&mut msg, cleaned, true);
        if msg.is_empty() {
            return None;
        }
        return Some(SerialCommand::SimBle(msg));
    }

    None
}

/// Parses a BLE NUS payload (plain text or structured command).
pub fn parse_ble_message(raw: &str) -> Result<Command, NodbookError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(NodbookError::EmptyInput);
    }

    if trimmed == "CLEAR" {
        return Ok(Command::ClearNotes);
    }
    if trimmed == "LIST" {
        return Ok(Command::ListNotes);
    }
    if trimmed == "PING" {
        return Ok(Command::Ping);
    }
    if let Some(id_str) = trimmed.strip_prefix("DEL:") {
        let id = id_str
            .trim()
            .parse::<u32>()
            .map_err(|_| NodbookError::InvalidCommand)?;
        if id == 0 {
            return Err(NodbookError::InvalidCommand);
        }
        return Ok(Command::DeleteNote(id));
    }
    if let Some(rest) = trimmed.strip_prefix("NOTE:") {
        let mut title = String::<MAX_TITLE_LEN>::new();
        let mut body = String::<MAX_BODY_LEN>::new();

        if let Some((raw_title, raw_body)) = rest.split_once('|') {
            push_sanitized(&mut title, raw_title.trim(), false);
            push_sanitized(&mut body, raw_body.trim(), true);
        } else {
            push_sanitized(&mut body, rest.trim(), true);
        }

        if body.is_empty() && !title.is_empty() {
            push_sanitized(&mut body, &title, true);
        }
        if body.is_empty() {
            return Err(NodbookError::EmptyInput);
        }
        return Ok(Command::AddNote { title, body });
    }

    let mut body = String::<MAX_BODY_LEN>::new();
    push_sanitized(&mut body, trimmed, true);
    if body.is_empty() {
        return Err(NodbookError::EmptyInput);
    }
    Ok(Command::AddNote {
        title: String::new(),
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_serial_commands() {
        assert_eq!(
            parse_serial_line("KEY:SELECT\r\n"),
            Some(SerialCommand::Key(KeyEvent::Select))
        );
        assert_eq!(parse_serial_line("KEY:BOGUS"), None);
        match parse_serial_line("SIMBLE: Buy milk \n") {
            Some(SerialCommand::SimBle(s)) => assert_eq!(s.as_str(), "Buy milk"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parses_ble_commands_and_rejects_invalid() {
        assert_eq!(parse_ble_message("   "), Err(NodbookError::EmptyInput));
        assert_eq!(parse_ble_message("CLEAR"), Ok(Command::ClearNotes));
        assert_eq!(parse_ble_message("LIST"), Ok(Command::ListNotes));
        assert_eq!(parse_ble_message("PING"), Ok(Command::Ping));
        assert_eq!(parse_ble_message("DEL:7"), Ok(Command::DeleteNote(7)));
        assert_eq!(parse_ble_message("DEL:0"), Err(NodbookError::InvalidCommand));
        assert_eq!(parse_ble_message("DEL:abc"), Err(NodbookError::InvalidCommand));

        match parse_ble_message("NOTE:Pitch|Send deck") {
            Ok(Command::AddNote { title, body }) => {
                assert_eq!(title.as_str(), "Pitch");
                assert_eq!(body.as_str(), "Send deck");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
