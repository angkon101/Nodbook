# Spec: Nodbook Rust Architecture — V1

Status: active

## Objective

Migrate Nodbook from the C++/PlatformIO prototype to a memory-safe, `#![no_std]` Rust workspace targeting the **Pro Micro nRF52840** while preserving full compatibility with the browser Virtual OLED simulator (`tools/sim_server.py` + `tools/index.html`) and Web Bluetooth companion (`web/index.html`).

## Capability Map

| Module ID | Responsibility | Depends On |
| :--- | :--- | :--- |
| `nodbook-core` | `#![no_std]` domain types, `NoteManager`, `CommandParser`, `NodbookApp` state machine, `PageFramebuffer128x64` (`embedded-graphics`), snapshot codec, HAL traits | — |
| `nodbook-sim-host` | Native PC binary bridging `nodbook-core` over `stdin`/`stdout` (`FRAME:` / `KEY:` / `SIMBLE:`) for hardware-free browser simulation & integration testing | `nodbook-core` |
| `nodbook-firmware` | `embassy-nrf` async firmware for Pro Micro nRF52840 (USB CDC serial bridge, NVMC flash storage, optional `ssd1306` I2C OLED, optional GPIO buttons) | `nodbook-core` |
| `tools` & `web` | Python SSE bridge (`sim_server.py` supporting hardware serial, `--rust-host`, and `--mock`), browser canvas (`tools/index.html`), Web Bluetooth companion (`web/index.html`) | — |

Build order: `nodbook-core` → `nodbook-sim-host` & `nodbook-firmware` → `tools`.

## Tech Stack

- **Language**: Rust (2021 edition) + Python 3.11+ (`tools/sim_server.py`)
- **Core (`no_std`)**: `heapless 0.8`, `embedded-graphics 0.8`
- **Firmware (`thumbv7em-none-eabihf`)**: `embassy-executor`, `embassy-nrf`, `embassy-time`, `embassy-usb`, `cortex-m`, `cortex-m-rt`, `panic-halt`, optional `ssd1306`
- **Tests & Quality**: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `python -m unittest`

## Commands

```powershell
.\scripts\dev.ps1 doctor       # Verify Rust, thumbv7em target, pyserial, COM port
.\scripts\dev.ps1 test         # Run Rust host tests + Python simulator tests
.\scripts\dev.ps1 lint         # Run cargo fmt --check + cargo clippy
.\scripts\dev.ps1 sim-rust     # Run browser OLED simulator backed by Rust nodbook-sim-host
.\scripts\dev.ps1 build-fw     # Cross-compile nRF52840 firmware (thumbv7em-none-eabihf)
.\scripts\dev.ps1 uf2          # Convert firmware ELF to nodbook.uf2 for bootloader drag-and-drop
```

## Boundaries

- **Always**: Keep `nodbook-core` `#![no_std]` and `#![forbid(unsafe_code)]`; deny `unwrap()` in production crates; sanitize all external serial/BLE input lengths and control characters.
- **Ask first**: Changing `memory.x` flash offsets or modifying SoftDevice/bootloader regions.
- **Never**: Commit secrets, silently ignore Clippy warnings, or allocate unbounded heap memory in core firmware loops.

## Success Criteria

1. `nodbook-core` compiles with zero `unsafe` and zero `std` dependency.
2. `PageFramebuffer128x64` produces valid 1,024-byte (2,048 hex char) `FRAME:` payloads rendered cleanly by `tools/index.html`.
3. `nodbook-sim-host` runs the exact same `NodbookApp` code on PC as the MCU firmware.
4. `firmware` cross-compiles cleanly for `thumbv7em-none-eabihf` and packages as a `.uf2` for the Adafruit nRF52 bootloader.
