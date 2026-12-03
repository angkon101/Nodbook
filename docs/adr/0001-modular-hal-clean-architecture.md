# ADR-0001: Modular Hexagonal HAL Architecture for Firmware

- **Status**: Accepted
- **Date**: 2026-12-03
- **Deciders**: Nodbook Engineering

## Context and Problem Statement

The initial Nodbook prototype in `src/main.cpp` placed BLE advertising, `U8g2` drawing, USB Serial framing, note storage (`Arduino String` arrays), and UI navigation inside a single 192-line file. While great for proving the concept, this structure:
1. Prevents running automated unit tests on a PC (`native` PlatformIO environment) because `Arduino.h`, `bluefruit.h`, and `U8g2lib.h` are directly coupled into business logic.
2. Uses dynamic `Arduino String` allocations on a 256 KB Cortex-M4F MCU, risking heap fragmentation over long-running uptime.
3. Mixes persistence, display transport, and input polling, making hardware upgrades (LittleFS, physical OLED/E-Ink, GPIO buttons) invasive.

## Decision Drivers

1. Core note logic and UI state transitions must be 100% unit-testable on a desktop host without flashing hardware.
2. Zero dynamic heap churn in core data structures (fixed-capacity structs and buffers).
3. Clean substitution of display, storage, BLE, and button drivers via small C++ interfaces.

## Considered Options

1. **Keep single-file `src/main.cpp` with `#ifdef` blocks**
2. **Modular Hexagonal HAL (`lib/nodbook_core` + `lib/nodbook_hal_nrf52` + `lib/nodbook_hal_native`)**
3. **Full RTOS task-per-module split (FreeRTOS queues/tasks for each peripheral)**

## Decision Outcome

Chosen option: **"Modular Hexagonal HAL"**, because it keeps runtime overhead near zero (no extra RTOS stack allocation per module) while strictly enforcing that `lib/nodbook_core` has zero dependency on Arduino or hardware SDK headers.

### Positive Consequences
- `pio test -e native` tests all note CRUD, wrapping/pagination, command parsing, and screen navigation on any PC.
- `src/main.cpp` shrinks to a readable composition root.
- Hardware drivers (`U8g2`, `LittleFS`, `Bluefruit`, `GPIO`) live in isolated adapters.

### Negative Consequences / Trade-Offs
- Slightly more files and boilerplate interface headers compared to a single `.cpp` file.
- Mitigation: Keep interfaces minimal (4–6 methods each) and strictly avoid over-engineered factories or templates.
