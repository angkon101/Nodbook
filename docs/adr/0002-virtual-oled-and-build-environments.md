# ADR-0002: Virtual OLED Default (`U8G2_NULL`) with Compile-Time Hardware Flags

- **Status**: Accepted
- **Date**: 2026-12-03
- **Deciders**: Nodbook Engineering

## Context and Problem Statement

Nodbook is actively developed on Windows before soldering a physical OLED or E-Ink panel to the Pro Micro nRF52840. We need a zero-friction way to render and inspect the UI in the browser simulator by default while allowing instant switching to physical hardware (`SSD1306`, `SH1106`, or `GxEPD2`) via build configuration.

## Decision Drivers

1. Out-of-the-box firmware upload must work on a bare Pro Micro nRF52840 with no display attached.
2. Switching to a physical I2C OLED should not require editing `src/main.cpp` or UI rendering code.
3. Physical OLED builds should optionally keep serial frame streaming enabled during hardware bring-up.

## Considered Options

1. **Edit `src/main.cpp` constructor line manually for each display**
2. **Compile-time PlatformIO build environments + `NODBOOK_DISPLAY_*` and `NODBOOK_SIM_STREAM` flags**
3. **Runtime auto-detection via I2C bus scan**

## Decision Outcome

Chosen option: **"Compile-time PlatformIO build environments + `NODBOOK_DISPLAY_*` flags"**, because compiling only the selected U8g2/display driver avoids bloating flash/RAM with unused display drivers while keeping `nodbook_sim` (`U8G2_NULL`) as the default environment.

### Positive Consequences
- `pio run` (default `nodbook_sim`) builds `U8G2_NULL` + `NODBOOK_SIM_STREAM=1`.
- `pio run -e nodbook_oled` builds `U8G2_SSD1306_128X64_NONAME_F_HW_I2C` without touching source files.
- `pio run -e nodbook_sh1106` builds `U8G2_SH1106_128X64_NONAME_F_HW_I2C`.

### Negative Consequences / Trade-Offs
- Switching display types requires rebuilding and re-flashing the chosen environment.
- Mitigation: Documented clear PlatformIO environments in `platformio.ini` and VS Code tasks.
