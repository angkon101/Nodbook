# System Architecture: Nodbook (Rust Workspace)

## 1. Architectural Overview & Style Justification

- **Selected Style**: **Modular Hexagonal Workspace (`no_std` Core + Host Simulator + Embassy Async Firmware)**
- **Target MCU**: Nordic nRF52840 (ARM Cortex-M4F @ 64 MHz, 256 KB RAM, 1 MB Flash, USB CDC, BLE 5.x)
- **Justification**:
  - `crates/nodbook-core` is `#![no_std]` and `#![forbid(unsafe_code)]`, compiling natively on Windows/Linux/macOS for millisecond unit testing (`cargo test`) and cross-compiling cleanly to `thumbv7em-none-eabihf`.
  - Using `embedded-graphics` inside `PageFramebuffer128x64` gives pixel-exact `128×64` page-major monochrome rendering (`1,024` bytes) for the Virtual OLED simulator over USB Serial (`FRAME:<2048 hex>`), while keeping `ssd1306` / `sh1106` / E-Ink hardware drivers drop-in compatible via `DrawTarget<Color = BinaryColor>`.
  - `crates/nodbook-sim-host` runs the real `NodbookApp` natively on the developer's PC so UI and protocol changes are verified before flashing hardware.

---

## 2. System Context & Crate Topology

```mermaid
flowchart LR
    User([User])
    SimUI["Browser Virtual OLED\n(tools/index.html)"]
    SimSrv["Python Bridge\n(tools/sim_server.py)"]
    HostBin["Rust Host Simulator\n(crates/nodbook-sim-host)"]
    Device["nRF52840 Firmware\n(firmware/ - Embassy Async)"]
    Core["crates/nodbook-core\n(#![no_std], #![forbid(unsafe_code)])"]

    User -->|Clicks buttons / injects notes| SimUI
    SimUI <-->|HTTP POST & SSE| SimSrv
    SimSrv <-->|stdio FRAME / KEY / SIMBLE| HostBin
    SimSrv <-->|USB CDC Serial FRAME / KEY / SIMBLE| Device
    HostBin --> Core
    Device --> Core
```

---

## 3. Resource Budgets & Memory Layout

| Resource | Total Available | Target Budget | Notes |
| :--- | :--- | :--- | :--- |
| **RAM** | 256 KB | < 32 KB static | `heapless::Vec<Note, 32>` + `[u8; 1024]` framebuffer + Embassy USB buffers; zero heap allocator |
| **Flash** | 1 MB | < 128 KB code + 8 KB storage | Reserved 2 × 4 KB NVMC flash pages for atomic `NOD1` note snapshots |
| **Display Buffer** | 128 × 64 mono | 1,024 bytes | 8 pages × 128 columns (`SSD1306` page-major layout) |
| **USB CDC** | 12 Mbps Full-Speed | ~2,056 bytes/frame | Emitted only when dirty or every 1,000 ms heartbeat |

### nRF52840 Bootloader Flash Map (`firmware/memory.x`)

- **With S140 SoftDevice pre-flashed (common Pro Micro / Nice!Nano default)**: `FLASH ORIGIN = 0x00026000` (or `0x00027000` for S140 v7), `RAM ORIGIN = 0x20020000`.
- **Bare-metal UF2 without SoftDevice**: `FLASH ORIGIN = 0x00001000`, `RAM ORIGIN = 0x20000008`.
- **Reserved Note Storage**: Top application flash pages below bootloader (`0x000F_0000 .. 0x000F_2000`, 8 KB) — verify against your board's exact UF2 bootloader version before enabling NVMC writes.

---

## 4. Security & Input Boundaries

- All serial and BLE strings are bounded to `MAX_BODY_LEN` (`384` bytes), trimmed, and stripped of control characters before entering `NoteManager`.
- Numeric IDs (`DEL:<id>`) are parsed strictly with checked integer conversion (`u32::from_str`), rejecting overflow or trailing junk.
- Snapshot persistence (`NOD1`) verifies magic header, format version, record count bounds (`<= MAX_NOTES`), and an FNV-1a checksum before restoring state.
