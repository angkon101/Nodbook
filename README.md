# Nodbook

<p align="center">
  <img src="docs/nrf52840-anim.svg" alt="Nodbook Pro Micro nRF52840 Animated Architecture" width="900" />
</p>

A portable, ultra-low-power **note-taking companion device** built on the **Pro Micro nRF52840**, developed with **VS Code + PlatformIO** on Windows, featuring a **virtual 128×64 OLED simulator** so you can build and test the full UI and BLE workflow before wiring physical hardware.

---

## Key Features & Hardware Facts

| Component | Specification |
| :--- | :--- |
| **MCU** | Nordic **nRF52840** — ARM Cortex-M4F @ 64 MHz |
| **Memory** | 256 KB RAM · 1 MB Internal Flash |
| **Wireless** | **BLE 5.0**, IEEE 802.15.4 (Thread/Zigbee), 2.4 GHz *(no Wi-Fi)* |
| **Bootloader** | Adafruit nRF52 (`VID_239A / PID_8029`) — USB flashing without J-Link |
| **Display** | Virtual 128×64 `U8g2` OLED simulator over USB Serial (hardware-ready for I2C OLED or SPI E-Ink) |

> **Why BLE-only?** Cloud/laptop sync runs through a companion app (e.g., Web Bluetooth or nRF Connect) over BLE, allowing days to weeks of battery life on a small LiPo cell.

---

## Project Structure

```text
Nodbook/
├── platformio.ini          # PlatformIO config (adafruit_feather_nrf52840 + Arduino)
├── src/
│   └── main.cpp            # BLE UART (NUS) + U8g2 virtual OLED framebuffer firmware
├── tools/
│   ├── sim_server.py       # Python USB Serial <-> SSE bridge (http://localhost:8765)
│   └── index.html          # Browser 128×64 pixel OLED simulator + virtual buttons
├── docs/
│   └── nrf52840-anim.svg   # Animated nRF52840 architecture diagram
├── .vscode/
│   └── tasks.json          # VS Code background task for the display simulator
├── Nodbook_Guide.md        # Complete step-by-step setup, firmware, and roadmap guide
└── README.md
```

---

## Quick Start

1. **Install prerequisites:** VS Code + **PlatformIO IDE** extension, Python 3.10+, and `pyserial`:
   ```bash
   pip install pyserial
   ```
2. **Build & Upload firmware** to the Pro Micro nRF52840 (`COM5` in [`platformio.ini`](platformio.ini)):
   - PlatformIO → **Build** (`Ctrl+Alt+B`) → **Upload** (`Ctrl+Alt+U`)
   - *(If upload times out, double-tap `RST` to GND to enter UF2 bootloader mode.)*
3. **Launch the Virtual OLED Simulator:**
   ```bash
   python tools/sim_server.py COM5
   ```
   Then open **`http://localhost:8765`** (or VS Code `Simple Browser: Show`).
4. **Send notes over BLE:**
   - Open **nRF Connect** on your phone → scan & connect to **`Nodbook`**.
   - Write UTF-8 text to the **Nordic UART Service (RX)** characteristic — each message appears live on the virtual OLED.

For full details, pinout notes, troubleshooting, and the hardware roadmap, see **[Nodbook_Guide.md](Nodbook_Guide.md)**.
