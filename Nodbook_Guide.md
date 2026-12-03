# Nodbook: Complete Development Guide

A pocket note-taking companion device built on the **Pro Micro nRF52840**, developed in **VS Code + PlatformIO** on Windows, with a **virtual OLED display simulator** so no physical display is needed.

---

## Table of Contents

1. [Project Overview](#1-project-overview)
2. [Hardware Facts](#2-hardware-facts)
3. [Design Decisions](#3-design-decisions)
4. [Development Environment Setup](#4-development-environment-setup)
5. [Project Structure](#5-project-structure)
6. [platformio.ini](#6-platformioini)
7. [First Test Firmware (Blink + Serial + BLE)](#7-first-test-firmware-blink--serial--ble)
8. [Build and Upload](#8-build-and-upload)
9. [BLE Verification](#9-ble-verification)
10. [Virtual Display Simulator](#10-virtual-display-simulator)
11. [Running the Simulator](#11-running-the-simulator)
12. [Troubleshooting](#12-troubleshooting)
13. [Git Setup](#13-git-setup)
14. [Roadmap](#14-roadmap)
15. [Moving to Real Hardware](#15-moving-to-real-hardware)

---

## 1. Project Overview

Nodbook is a small portable note device. Notes are sent from a phone or laptop over Bluetooth Low Energy (BLE), stored on the device, and read on a small display using buttons.

**Key points**

- The nRF52840 has **no Wi-Fi**. It has BLE 5.x, IEEE 802.15.4 (Thread/Zigbee), and proprietary 2.4 GHz.
- Cloud sync is done through a phone or laptop app (Web Bluetooth) that talks to the device over BLE.
- BLE-only keeps battery life in the range of days to weeks.

---

## 2. Hardware Facts

| Item | Spec |
| :--- | :--- |
| MCU | nRF52840, ARM Cortex-M4F @ 64 MHz |
| RAM | 256 KB |
| Flash | 1 MB (roughly 200-500+ KB usable for storage depending on framework) |
| Radio | BLE 5.x, 802.15.4, proprietary 2.4 GHz |
| Bootloader | Adafruit nRF52 bootloader (`VID_239A / PID_8029`), flash over USB without a J-Link |
| Storage options | Internal flash (LittleFS), optional SPI microSD |

A 500-character plain-text note is about 0.5 KB, so hundreds to a thousand notes fit in internal flash.

### Display options (for later)

| Display | Pros | Cons |
| :--- | :--- | :--- |
| 0.96" / 1.3" OLED (SSD1306 / SH1106, I2C) | Cheap, 2 data pins, fast | Small, draws 10-20 mA when on |
| 2.13" / 2.9" E-Ink (SPI) | Paper-like, 0 mA to hold an image | 0.3-2 s refresh, pricier |
| 1.3"-2.0" color TFT (ST7789, SPI) | Color, high resolution | Backlight drains battery |

### Input options

- **A:** Phone/laptop sends notes over BLE; device is for reading and checking off (easiest).
- **B:** Mini keyboard on the device (I2C CardKB, BBQ20-style, or a custom key matrix).
- **C:** Voice capture with a PDM/I2S mic, streamed over BLE for speech-to-text on the phone (advanced).

---

## 3. Design Decisions

- **Framework:** Arduino on PlatformIO (better library and project management than Arduino IDE).
- **Board definition:** `adafruit_feather_nrf52840`. Your board has a Pro Micro layout, so pin numbers must be **raw GPIO numbers**: `P0.xx = xx`, `P1.xx = 32 + xx`.
- **Display:** Firmware renders a 128x64 framebuffer with U8g2 using the `U8G2_NULL` device, streams it over USB Serial to a Python server, which shows it in the VS Code Simple Browser.

---

## 4. Development Environment Setup

1. Install **VS Code**: https://code.visualstudio.com
2. Install **Python 3.10+**. Tick **Add to PATH** during install.
3. Install **Git**: https://git-scm.com
4. In VS Code, install the **PlatformIO IDE** extension, then restart VS Code.
5. On your phone, install **nRF Connect** (Android/iOS) for BLE testing.
6. In a terminal, install the serial library for the simulator:

```bash
pip install pyserial
```

---

## 5. Project Structure

Create a new PlatformIO project (Home → New Project):

- **Name:** `Nodbook`
- **Board:** Adafruit Feather nRF52840 Express
- **Framework:** Arduino

Final layout:

```
Nodbook/
├── platformio.ini
├── src/
│   └── main.cpp
├── include/
├── lib/
├── tools/
│   ├── sim_server.py
│   └── index.html
├── web/                 <- future Web Bluetooth companion app
├── docs/
├── .vscode/
│   └── tasks.json
└── .gitignore
```

---

## 6. platformio.ini

```ini
[env:nodbook]
platform = nordicnrf52
board = adafruit_feather_nrf52840
framework = arduino

monitor_speed = 115200
upload_port = COM5      ; change if your port differs
monitor_port = COM5

build_flags =
    -DNODBOOK_DEBUG=1

lib_deps =
    adafruit/Adafruit TinyUSB Library
    olikraus/U8g2
    ; zinggjm/GxEPD2          ; uncomment for E-Ink later
```

---

## 7. First Test Firmware (Blink + Serial + BLE)

Use this first to confirm toolchain, USB flashing, and BLE all work. Put it in `src/main.cpp`.

```cpp
#include <Arduino.h>
#include <bluefruit.h>

BLEUart bleuart;

#ifndef LED_BUILTIN
#define LED_BUILTIN 15   // commonly P0.15 on Pro Micro nRF52840 clones
#endif

void connect_callback(uint16_t conn_handle) {
  Serial.println("BLE connected");
}

void disconnect_callback(uint16_t conn_handle, uint8_t reason) {
  Serial.println("BLE disconnected");
}

void startAdvertising() {
  Bluefruit.Advertising.addFlags(BLE_GAP_ADV_FLAGS_LE_ONLY_GENERAL_DISC_MODE);
  Bluefruit.Advertising.addTxPower();
  Bluefruit.Advertising.addService(bleuart);
  Bluefruit.ScanResponse.addName();
  Bluefruit.Advertising.restartOnDisconnect(true);
  Bluefruit.Advertising.setInterval(32, 244);
  Bluefruit.Advertising.setFastTimeout(30);
  Bluefruit.Advertising.start(0);
}

void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
  Serial.begin(115200);
  uint32_t t = millis();
  while (!Serial && millis() - t < 3000) delay(10);

  Serial.println("Nodbook booting...");

  Bluefruit.begin();
  Bluefruit.setTxPower(4);
  Bluefruit.setName("Nodbook");
  Bluefruit.Periph.setConnectCallback(connect_callback);
  Bluefruit.Periph.setDisconnectCallback(disconnect_callback);

  bleuart.begin();
  startAdvertising();

  Serial.println("Advertising as 'Nodbook'");
}

void loop() {
  digitalToggle(LED_BUILTIN);
  delay(500);

  while (bleuart.available()) {
    char c = (char)bleuart.read();
    Serial.write(c);
    bleuart.write(c);   // echo back to phone
  }
}
```

---

## 8. Build and Upload

- **Build:** PlatformIO sidebar → `nodbook` → Build (`Ctrl+Alt+B`). The first build downloads the toolchain and takes a while.
- **Upload:** Connect the board by USB, then Upload (`Ctrl+Alt+U`).
- **Serial Monitor:** PlatformIO → Monitor (`Ctrl+Alt+S`). Expect `Nodbook booting...` and `Advertising as 'Nodbook'`.

### If upload fails: enter bootloader mode

1. Short **RST to GND twice quickly** (double-tap reset).
2. The LED will fade/pulse and a USB drive (commonly `NICENANO` or `FTHR840BOOT`) appears.
3. Run Upload again. PlatformIO flashes via the Adafruit bootloader over serial, so you normally do not need to copy files to the drive manually.

---

## 9. BLE Verification

1. Open **nRF Connect** on your phone → **Scan**.
2. Find `Nodbook` → **Connect**.
3. Expand **Nordic UART Service**, write text to the **RX** characteristic (format: Text/UTF8).
4. The text appears in the Serial Monitor and is echoed back on TX.

If this works, toolchain + USB flashing + BLE are all confirmed.

---

## 10. Virtual Display Simulator

The firmware draws a 128x64 OLED-style framebuffer, sends it over USB Serial as hex, and a Python server forwards it to a browser page. Virtual buttons (Up/Down/Select/Back) send key presses back over Serial.

### 10.1 Replace `src/main.cpp`

```cpp
#include <Arduino.h>
#include <bluefruit.h>
#include <U8g2lib.h>

#ifndef LED_BUILTIN
#define LED_BUILTIN 15
#endif

// ---------- Display (virtual) ----------
// For a real OLED later, replace the line below with e.g.:
// U8G2_SSD1306_128X64_NONAME_F_HW_I2C u8g2(U8G2_R0, U8X8_PIN_NONE);
U8G2_NULL u8g2(U8G2_R0);

static const int MAX_NOTES = 16;
static const int COLS      = 21;   // 128px / 6px font
static const int VISIBLE   = 5;    // lines below the header

BLEUart bleuart;

String notes[MAX_NOTES];
int noteCount = 0;

enum Screen { SCR_LIST, SCR_READ };
Screen screen = SCR_LIST;
int sel = 0;
int scrollLine = 0;
bool dirty = true;
uint32_t lastFrame = 0;
uint32_t lastBlink = 0;
String inBuf;

// ---------- Notes ----------
void addNote(String s) {
  s.trim();
  if (s.length() == 0) return;
  if (noteCount == MAX_NOTES) {
    for (int i = 1; i < MAX_NOTES; i++) notes[i - 1] = notes[i];
    noteCount--;
  }
  notes[noteCount++] = s;
  dirty = true;
}

// ---------- Rendering ----------
void drawHeader(const char* t) {
  u8g2.drawBox(0, 0, 128, 11);
  u8g2.setDrawColor(0);
  u8g2.drawStr(2, 9, t);
  u8g2.setDrawColor(1);
}

void render() {
  u8g2.clearBuffer();
  u8g2.setFont(u8g2_font_6x10_tf);

  if (screen == SCR_LIST) {
    char h[24];
    snprintf(h, sizeof(h), "Nodbook (%d)", noteCount);
    drawHeader(h);

    if (noteCount == 0) {
      u8g2.drawStr(0, 26, "No notes yet.");
      u8g2.drawStr(0, 38, "Send text via BLE.");
    } else {
      int top = max(0, min(sel - 2, noteCount - VISIBLE));
      for (int i = 0; i < VISIBLE; i++) {
        int idx = top + i;
        if (idx >= noteCount) break;
        String line = String(idx == sel ? ">" : " ") + notes[idx];
        if (line.length() > COLS) line = line.substring(0, COLS);
        u8g2.drawStr(0, 22 + i * 10, line.c_str());
      }
    }
  } else {
    char h[24];
    snprintf(h, sizeof(h), "Note %d/%d", sel + 1, noteCount);
    drawHeader(h);
    const String& t = notes[sel];
    int total = (t.length() + COLS - 1) / COLS;
    for (int i = 0; i < VISIBLE; i++) {
      int li = scrollLine + i;
      if (li >= total) break;
      String part = t.substring(li * COLS, li * COLS + COLS);
      u8g2.drawStr(0, 22 + i * 10, part.c_str());
    }
  }
}

// ---------- Frame -> PC ----------
void sendFrame() {
  const uint8_t* b = u8g2.getBufferPtr();
  const size_t n = 128 * 64 / 8;           // 1024 bytes
  static char line[6 + 2 * 1024 + 2];
  static const char* H = "0123456789abcdef";
  memcpy(line, "FRAME:", 6);
  for (size_t i = 0; i < n; i++) {
    line[6 + 2 * i]     = H[b[i] >> 4];
    line[6 + 2 * i + 1] = H[b[i] & 0x0F];
  }
  line[6 + 2 * n] = '\n';
  Serial.write((const uint8_t*)line, 7 + 2 * n);
}

// ---------- Input ----------
void handleKey(const String& k) {
  if (k == "UP") {
    if (screen == SCR_LIST) sel = max(0, sel - 1);
    else scrollLine = max(0, scrollLine - 1);
  } else if (k == "DOWN") {
    if (screen == SCR_LIST) {
      if (noteCount > 0) sel = min(noteCount - 1, sel + 1);
    } else {
      int total = (notes[sel].length() + COLS - 1) / COLS;
      if (scrollLine < total - VISIBLE) scrollLine++;
    }
  } else if (k == "SELECT") {
    if (screen == SCR_LIST && noteCount > 0) { screen = SCR_READ; scrollLine = 0; }
  } else if (k == "BACK") {
    if (screen == SCR_READ) screen = SCR_LIST;
  }
  dirty = true;
}

void pollSerial() {
  while (Serial.available()) {
    char c = (char)Serial.read();
    if (c == '\n') {
      inBuf.trim();
      if (inBuf.startsWith("KEY:")) handleKey(inBuf.substring(4));
      inBuf = "";
    } else if (c != '\r' && inBuf.length() < 64) {
      inBuf += c;
    }
  }
}

// ---------- BLE ----------
void startAdvertising() {
  Bluefruit.Advertising.addFlags(BLE_GAP_ADV_FLAGS_LE_ONLY_GENERAL_DISC_MODE);
  Bluefruit.Advertising.addTxPower();
  Bluefruit.Advertising.addService(bleuart);
  Bluefruit.ScanResponse.addName();
  Bluefruit.Advertising.restartOnDisconnect(true);
  Bluefruit.Advertising.setInterval(32, 244);
  Bluefruit.Advertising.setFastTimeout(30);
  Bluefruit.Advertising.start(0);
}

void pollBle() {
  if (!bleuart.available()) return;
  String chunk;
  while (bleuart.available()) chunk += (char)bleuart.read();
  Serial.print("BLE note: ");
  Serial.println(chunk);
  addNote(chunk);   // each BLE write becomes a new note
}

// ---------- Arduino ----------
void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
  Serial.begin(115200);
  uint32_t t = millis();
  while (!Serial && millis() - t < 3000) delay(10);

  u8g2.begin();

  Bluefruit.begin();
  Bluefruit.setTxPower(4);
  Bluefruit.setName("Nodbook");
  bleuart.begin();
  startAdvertising();

  addNote("Welcome to Nodbook!");
  addNote("Startup idea: draft the pitch deck");
  addNote("Research: update paper reading list");
  Serial.println("Nodbook ready");
}

void loop() {
  pollSerial();
  pollBle();

  if (millis() - lastBlink > 500) { digitalToggle(LED_BUILTIN); lastBlink = millis(); }

  // send a frame when dirty, or every 1 s for newly opened viewers
  if (dirty || millis() - lastFrame > 1000) {
    if (dirty) { render(); dirty = false; }
    sendFrame();
    lastFrame = millis();
  }
  delay(10);
}
```

### 10.2 `tools/sim_server.py`

```python
import sys, os, json, time, queue, threading
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler
from urllib.parse import urlparse, parse_qs
import serial

PORT = sys.argv[1] if len(sys.argv) > 1 else "COM5"
HTTP_PORT = 8765
HERE = os.path.dirname(os.path.abspath(__file__))

clients, clients_lock = [], threading.Lock()
last_frame = None
ser, ser_lock = None, threading.Lock()


def broadcast(msg):
    data = json.dumps(msg)
    with clients_lock:
        for q in clients:
            q.put(data)


def serial_loop():
    global ser, last_frame
    while True:
        try:
            s = serial.Serial(PORT, 115200, timeout=0.2)
            s.dtr = True
            with ser_lock:
                ser = s
            broadcast({"t": "status", "d": f"connected: {PORT}"})
            while True:
                line = s.readline().decode("utf-8", "replace").strip()
                if not line:
                    continue
                if line.startswith("FRAME:"):
                    last_frame = line[6:]
                    broadcast({"t": "frame", "d": last_frame})
                else:
                    broadcast({"t": "log", "d": line})
        except Exception as e:
            with ser_lock:
                ser = None
            broadcast({"t": "status", "d": f"disconnected ({e}). retrying..."})
            time.sleep(1)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        path = urlparse(self.path).path
        if path == "/":
            with open(os.path.join(HERE, "index.html"), "rb") as f:
                body = f.read()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif path == "/events":
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-cache")
            self.end_headers()
            q = queue.Queue()
            with clients_lock:
                clients.append(q)
            if last_frame:
                q.put(json.dumps({"t": "frame", "d": last_frame}))
            try:
                while True:
                    try:
                        data = q.get(timeout=15)
                        self.wfile.write(f"data: {data}\n\n".encode())
                    except queue.Empty:
                        self.wfile.write(b": ping\n\n")
                    self.wfile.flush()
            except OSError:
                pass
            finally:
                with clients_lock:
                    clients.remove(q)
        else:
            self.send_error(404)

    def do_POST(self):
        u = urlparse(self.path)
        if u.path == "/key":
            k = parse_qs(u.query).get("k", [""])[0]
            if k in ("UP", "DOWN", "SELECT", "BACK"):
                with ser_lock:
                    if ser:
                        try:
                            ser.write(f"KEY:{k}\n".encode())
                        except Exception:
                            pass
            self.send_response(204)
            self.end_headers()
        else:
            self.send_error(404)


class Server(ThreadingHTTPServer):
    daemon_threads = True


if __name__ == "__main__":
    threading.Thread(target=serial_loop, daemon=True).start()
    print(f"Nodbook simulator: http://localhost:{HTTP_PORT}  (serial {PORT})")
    Server(("127.0.0.1", HTTP_PORT), Handler).serve_forever()
```

### 10.3 `tools/index.html`

```html
<!doctype html>
<html>
<head>
<meta charset="utf-8">
<title>Nodbook Simulator</title>
<style>
  body { background:#14161a; color:#cbd5e1; font-family:system-ui,sans-serif; margin:0; padding:16px; }
  h3 { margin:0 0 4px; }
  #status { font-size:12px; color:#8b95a5; margin-bottom:12px; }
  .device { display:inline-block; background:#222733; padding:16px; border-radius:14px; }
  canvas { background:#000; border:4px solid #0b0d10; border-radius:4px; display:block; image-rendering:pixelated; }
  .pad { display:grid; grid-template-columns:repeat(4,1fr); gap:8px; margin-top:12px; }
  button { background:#3b4256; color:#fff; border:0; padding:10px 0; border-radius:8px; cursor:pointer; font-size:14px; }
  button:hover { background:#4d5670; } button:active { background:#6b7692; }
  #log { margin-top:14px; background:#0b0d10; padding:8px; height:140px; overflow:auto;
         font:12px ui-monospace,Consolas,monospace; border-radius:6px; white-space:pre-wrap; }
  small { color:#6b7280; }
</style>
</head>
<body>
<h3>Nodbook Simulator (128x64)</h3>
<div id="status">connecting...</div>
<div class="device">
  <canvas id="c" width="640" height="320"></canvas>
  <div class="pad">
    <button onclick="key('UP')">▲ Up</button>
    <button onclick="key('DOWN')">▼ Down</button>
    <button onclick="key('SELECT')">● Select</button>
    <button onclick="key('BACK')">◀ Back</button>
  </div>
</div>
<br><small>Keyboard: ↑ ↓ Enter Esc/Backspace</small>
<div id="log"></div>
<script>
const W=128,H=64,S=5, ctx=document.getElementById('c').getContext('2d');
const FG='#7dd3fc', BG='#000';

function draw(hex){
  ctx.fillStyle=BG; ctx.fillRect(0,0,W*S,H*S);
  ctx.fillStyle=FG;
  for(let page=0; page<H/8; page++){
    for(let x=0; x<W; x++){
      const b=parseInt(hex.substr((page*W+x)*2,2),16);
      for(let bit=0; bit<8; bit++){
        if(b&(1<<bit)) ctx.fillRect(x*S,(page*8+bit)*S,S-1,S-1);
      }
    }
  }
}
function key(k){ fetch('/key?k='+k,{method:'POST'}); }
function log(t){
  const l=document.getElementById('log');
  l.textContent+=t+'\n'; l.scrollTop=l.scrollHeight;
}
document.addEventListener('keydown',e=>{
  const m={ArrowUp:'UP',ArrowDown:'DOWN',Enter:'SELECT',Escape:'BACK',Backspace:'BACK'}[e.key];
  if(m){ key(m); e.preventDefault(); }
});

const es=new EventSource('/events');
es.onmessage=e=>{
  const m=JSON.parse(e.data);
  if(m.t==='frame') draw(m.d);
  else if(m.t==='log') log(m.d);
  else if(m.t==='status') document.getElementById('status').textContent=m.d;
};
es.onerror=()=>document.getElementById('status').textContent='server offline';
</script>
</body>
</html>
```

### 10.4 `.vscode/tasks.json`

```json
{
  "version": "2.0.0",
  "tasks": [
    {
      "label": "Nodbook: Display Simulator",
      "type": "shell",
      "command": "python tools/sim_server.py COM5",
      "isBackground": true,
      "problemMatcher": [],
      "presentation": { "panel": "dedicated", "reveal": "always" }
    }
  ]
}
```

---

## 11. Running the Simulator

1. PlatformIO: **Build → Upload**. Keep Serial Monitor **closed**.
2. `Ctrl+Shift+P` → **Tasks: Run Task** → **Nodbook: Display Simulator**.
3. `Ctrl+Shift+P` → **Simple Browser: Show** → enter `http://localhost:8765`.
4. You should see the virtual OLED with 3 starter notes. Use ↑ ↓ Enter Esc, or the on-screen buttons.
5. In nRF Connect, connect to `Nodbook` and write text to the Nordic UART RX characteristic. Each write appears as a new note.

### Important rules

- **Only one program can hold COM5 at a time.** Stop the simulator (`Ctrl+C` in its terminal) before Upload or PlatformIO Monitor, then restart it afterward.
- The simulator auto-reconnects if you unplug and replug the board.
- `Serial.println(...)` debug output shows up in the simulator's log panel, so you do not need Serial Monitor.
- In nRF Connect, choose **Text (UTF8)** when writing.

---

## 12. Troubleshooting

| Problem | Fix |
| :--- | :--- |
| COM port not showing | Use a data cable (not charge-only). Check Device Manager. |
| Upload timeout | Double-tap reset to enter bootloader mode, then upload. |
| LED does not blink | Wrong `LED_BUILTIN` pin. Try `15` or `17`; clones differ. |
| Serial shows nothing | Check the monitor port is correct. `while(!Serial)` is capped at 3 s so it will not hang. |
| Pin numbers do not match | Board definition is Feather, your board is Pro Micro layout. Use raw GPIO numbers (`P0.xx = xx`, `P1.xx = 32 + xx`). |
| Simulator says "disconnected" | Another program (Monitor, Arduino IDE) holds COM5. Close it. |
| Simulator blank | Board not running the simulator firmware, or wrong COM port in `tasks.json`. |
| `Access denied` on COM5 | Same cause as above; stop other serial programs. |

> Pro Micro nRF52840 pinouts vary between clones. If you share the exact board name or seller, the pin mapping can be confirmed.

---

## 13. Git Setup

```bash
cd e:\nrf\Nodbook
git init
```

`.gitignore`:

```
.pio/
.vscode/*
!.vscode/tasks.json
*.uf2
__pycache__/
```

```bash
git add .
git commit -m "Initial setup: BLE + display simulator"
```

---

## 14. Roadmap

1. **Storage:** `InternalFileSystem` (LittleFS) so notes survive resets. CRUD with `id`, `title`, `body`, `updated_at`.
2. **Real display:** OLED (`U8g2`) or E-Ink (`GxEPD2`). For a 296x128 E-Ink the simulator canvas and frame size need to change.
3. **Input:** 3-4 buttons or a rotary encoder.
4. **Custom BLE GATT service** replacing Nordic UART: notes list, note read/write, sync/status characteristics.
5. **BLE security:** pairing/passkey so others cannot read your notes.
6. **Web Bluetooth companion app** in `web/index.html` (Chrome/Edge on laptop or Android, served from `localhost` or HTTPS). Write, edit, sync, and export Markdown/JSON.
7. **Low power:** deep sleep with button wake, LiPo (3.7 V, 300-500 mAh), battery % via ADC.
8. **Enclosure:** 3D-printed case or perfboard assembly.

---

## 15. Moving to Real Hardware

- **OLED:** change one line in `main.cpp`:

  ```cpp
  U8G2_SSD1306_128X64_NONAME_F_HW_I2C u8g2(U8G2_R0, U8X8_PIN_NONE);
  ```

  The UI code stays identical. Keep `sendFrame()` during development if you still want the simulator.
- **E-Ink:** switch to `GxEPD2`, and update the simulator's width/height and frame parsing for the new resolution.
- **Buttons:** replace the simulator's `KEY:` serial commands with GPIO reads that call the same `handleKey()` function.
