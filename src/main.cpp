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
