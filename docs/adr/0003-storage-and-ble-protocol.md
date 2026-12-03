# ADR-0003: Persistent LittleFS Note Storage and Structured BLE/Serial Protocol

- **Status**: Accepted
- **Date**: 2026-12-03
- **Deciders**: Nodbook Engineering

## Context and Problem Statement

In the initial prototype, notes were stored only in a volatile RAM array (`String notes[16]`), so all notes disappeared on reset or battery swap. Additionally, the BLE NUS characteristic only supported appending raw text, with no way to list, delete, clear, or test BLE ingestion over USB Serial when a phone is unavailable.

## Decision Drivers

1. Notes must survive resets on the nRF52840 using internal flash (`InternalFileSystem` / LittleFS).
2. Existing plain-text BLE writes from `nRF Connect` must continue working seamlessly without requiring framing headers.
3. Developers must be able to inject simulated BLE notes and commands from the desktop simulator UI (`SIMBLE:...`).

## Considered Options

1. **RAM-only storage + raw BLE append**
2. **Binary `INoteRepository` backed by LittleFS on nRF52840 (and in-memory on `native`) + backwards-compatible text/command parser**
3. **JSON file storage via `ArduinoJson`**

## Decision Outcome

Chosen option: **"Fixed-record binary `INoteRepository` backed by LittleFS + backwards-compatible command parser"**, because fixed-size binary records require zero external JSON parser library, have deterministic flash footprint and zero heap allocation, and validate integrity with a magic/version/CRC-style checksum.

### Positive Consequences
- Notes persist across reboots and USB unplugging (`InternalFileSystem`).
- Plain text sent via nRF Connect still creates a note immediately.
- Structured commands (`NOTE:title|body`, `DEL:id`, `CLEAR`, `LIST`, `PING`) enable full CRUD for the Web Bluetooth companion app (`web/index.html`) and simulator (`SIMBLE:...`).

### Negative Consequences / Trade-Offs
- Binary storage format changes require incrementing the format version number.
- Mitigation: Header includes explicit `magic` and `version` fields so incompatible older files reinitialize safely instead of crashing.
