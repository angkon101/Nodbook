# Nodbook (Rust Workspace)

<p align="center">
  <img src="docs/nrf52840-anim.svg" alt="Nodbook Pro Micro nRF52840 Animated Architecture" width="900" />
</p>

A portable, ultra-low-power **note-taking companion device** built on the **Pro Micro nRF52840** in **Rust (`#![no_std]` + Embassy)**, featuring a **shared 128×64 `embedded-graphics` framebuffer**, a **host PC simulator (`nodbook-sim-host`)**, a **browser Virtual OLED viewer**, and a **Web Bluetooth companion app**.

---

## Project Structure

```text
Nodbook/
├── Cargo.toml                      # Workspace root (nodbook-core + nodbook-sim-host)
├── crates/
│   ├── nodbook-core/               # #![no_std], #![forbid(unsafe_code)] domain, UI, framebuffer, snapshot codec
│   └── nodbook-sim-host/           # Native PC binary running nodbook-core over stdio for tools/sim_server.py
├── firmware/                       # Standalone Embassy async package for Pro Micro nRF52840
│   ├── Cargo.toml                  # thumbv7em-none-eabihf deps + feature flags (display-virtual / display-ssd1306)
│   ├── memory.x                    # Adafruit UF2 bootloader flash/RAM linker layout
│   └── src/main.rs                 # USB CDC-ACM + LED blink + NodbookApp event loop
├── tools/
│   ├── sim_server.py               # Serial / --rust-host / --mock <-> SSE bridge (http://localhost:8765)
│   └── index.html                  # Browser 128×64 pixel OLED simulator + BLE injector
├── tests/
│   └── test_sim_server.py          # Python unittest suite for simulator & mock device
├── web/
│   └── index.html                  # Web Bluetooth companion app (sync, compose, export MD/JSON)
├── spec/
│   └── SPEC-rust-v1.md             # System specification & capability map
├── docs/
│   ├── architecture.md             # C4 diagrams, flash map, resource budgets, security boundaries
│   └── adr/                        # Architecture Decision Records (ADR-0001..0004)
├── scripts/
│   └── dev.ps1                     # Windows dev CLI (doctor, test, lint, build-fw, uf2, sim-rust)
└── .github/workflows/ci.yml        # CI: rustfmt, clippy, cargo test, embedded cross-check, python unittest
```

---

## Quick Start (Windows)

1. **Install Rust & Python serial library:**
   ```powershell
   winget install Rustlang.Rustup
   .\scripts\dev.ps1 install-deps
   .\scripts\dev.ps1 doctor
   ```
2. **Run tests & lints:**
   ```powershell
   .\scripts\dev.ps1 test
   .\scripts\dev.ps1 lint
   ```
3. **Run the Virtual OLED Simulator using the real Rust core on PC (no board needed):**
   ```powershell
   .\scripts\dev.ps1 sim-rust
   ```
   *(Or `.\scripts\dev.ps1 sim-mock` for Python-only fallback without Rust, or `.\scripts\dev.ps1 sim` for hardware on `COM5`.)*
   Open **`http://localhost:8765`** in your browser or VS Code Simple Browser.
4. **Build `.uf2` firmware for Pro Micro nRF52840:**
   ```powershell
   cargo install elf2uf2-rs
   .\scripts\dev.ps1 uf2
   ```
   Double-tap `RST` to `GND` on the Pro Micro to mount `NICENANO` / `FTHR840BOOT`, then copy `nodbook.uf2` onto the drive.

---

## Documentation

- **[Specification (V1)](spec/SPEC-rust-v1.md)**
- **[System Architecture](docs/architecture.md)**
- **[ADR-0004: Rust & Embassy Migration](docs/adr/0004-rust-embassy-migration.md)**
- **[Original Development Guide](Nodbook_Guide.md)**
