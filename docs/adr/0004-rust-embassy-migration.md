# ADR-0004: Migrate Firmware & Simulator Host to Rust (`no_std` + Embassy)

- **Status**: Accepted
- **Date**: 2026-12-03
- **Deciders**: Nodbook Engineering

## Context and Problem Statement

The initial prototype used C++/PlatformIO (`src/main.cpp`), which required installing PlatformIO and a separate Windows host C++ compiler (`g++`/`cl`) to run native unit tests. The user requested switching the project language to **Rust** for memory safety, modern tooling (`cargo test`, `cargo clippy`, `cargo fmt`), and native PC simulation.

## Decision Drivers

1. Memory safety and zero heap allocation (`#![no_std]` with `heapless`) on the 256 KB RAM nRF52840.
2. Seamless host PC testing (`cargo test`) and live browser simulation (`nodbook-sim-host`) without hardware.
3. Compatibility with the existing browser Virtual OLED (`tools/index.html`) and Adafruit nRF52 UF2 bootloader (`VID_239A / PID_8029`).

## Considered Options

1. **CircuitPython** (fast scripting, higher RAM & idle power)
2. **Rust (`nodbook-core` `#![no_std]` + `nodbook-sim-host` + `embassy-nrf` firmware)**
3. **Keep C++ / PlatformIO**

## Decision Outcome

Chosen option: **"Rust (`nodbook-core` + `nodbook-sim-host` + `embassy-nrf`)"**, because `nodbook-core` compiles on both the host PC and Cortex-M4F, enforces `#![forbid(unsafe_code)]` in domain/UI logic, renders the exact 1,024-byte `FRAME:` buffer using `embedded-graphics`, and integrates directly with `tools/sim_server.py`.

### Positive Consequences
- Single language (`Rust`) across core domain logic, host simulator, and MCU firmware.
- `cargo test`, `cargo clippy`, and `cargo fmt` work natively on Windows with `rustup`.
- Zero-cost abstractions and compile-time display driver switching (`display-virtual` vs `display-ssd1306`).

### Negative Consequences / Trade-Offs
- Requires installing `rustup` + `thumbv7em-none-eabihf` target + `elf2uf2-rs` (or `cargo-hf2`) to build `.uf2` images.
- Mitigation: Automated checks and clear installation commands in `scripts/dev.ps1 doctor`.
