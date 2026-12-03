import argparse
import json
import os
import queue
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
DISPLAY_W = 128
DISPLAY_H = 64
VALID_KEYS = ("UP", "DOWN", "SELECT", "BACK")

# Minimal 5x7 ASCII font subset (space..~) for --mock software OLED rendering
_FONT5X7 = {
    " ": [0x00, 0x00, 0x00, 0x00, 0x00],
    "!": [0x00, 0x00, 0x5F, 0x00, 0x00],
    '"': [0x00, 0x07, 0x00, 0x07, 0x00],
    "#": [0x14, 0x7F, 0x14, 0x7F, 0x14],
    "%": [0x23, 0x13, 0x08, 0x64, 0x62],
    "(": [0x00, 0x1C, 0x22, 0x41, 0x00],
    ")": [0x00, 0x41, 0x22, 0x1C, 0x00],
    "+": [0x08, 0x08, 0x3E, 0x08, 0x08],
    ",": [0x00, 0x50, 0x30, 0x00, 0x00],
    "-": [0x08, 0x08, 0x08, 0x08, 0x08],
    ".": [0x00, 0x60, 0x60, 0x00, 0x00],
    "/": [0x20, 0x10, 0x08, 0x04, 0x02],
    "0": [0x3E, 0x51, 0x49, 0x45, 0x3E],
    "1": [0x00, 0x42, 0x7F, 0x40, 0x00],
    "2": [0x42, 0x61, 0x51, 0x49, 0x46],
    "3": [0x21, 0x41, 0x45, 0x4B, 0x31],
    "4": [0x18, 0x14, 0x12, 0x7F, 0x10],
    "5": [0x27, 0x45, 0x45, 0x45, 0x39],
    "6": [0x3C, 0x4A, 0x49, 0x49, 0x30],
    "7": [0x01, 0x71, 0x09, 0x05, 0x03],
    "8": [0x36, 0x49, 0x49, 0x49, 0x36],
    "9": [0x06, 0x49, 0x49, 0x29, 0x1E],
    ":": [0x00, 0x36, 0x36, 0x00, 0x00],
    "<": [0x08, 0x14, 0x22, 0x41, 0x00],
    "=": [0x14, 0x14, 0x14, 0x14, 0x14],
    ">": [0x00, 0x41, 0x22, 0x14, 0x08],
    "?": [0x02, 0x01, 0x51, 0x09, 0x06],
    "A": [0x7E, 0x11, 0x11, 0x11, 0x7E],
    "B": [0x7F, 0x49, 0x49, 0x49, 0x36],
    "C": [0x3E, 0x41, 0x41, 0x41, 0x22],
    "D": [0x7F, 0x41, 0x41, 0x22, 0x1C],
    "E": [0x7F, 0x49, 0x49, 0x49, 0x41],
    "F": [0x7F, 0x09, 0x09, 0x09, 0x01],
    "G": [0x3E, 0x41, 0x49, 0x49, 0x7A],
    "H": [0x7F, 0x08, 0x08, 0x08, 0x7F],
    "I": [0x00, 0x41, 0x7F, 0x41, 0x00],
    "J": [0x20, 0x40, 0x41, 0x3F, 0x01],
    "K": [0x7F, 0x08, 0x14, 0x22, 0x41],
    "L": [0x7F, 0x40, 0x40, 0x40, 0x40],
    "M": [0x7F, 0x02, 0x0C, 0x02, 0x7F],
    "N": [0x7F, 0x04, 0x08, 0x10, 0x7F],
    "O": [0x3E, 0x41, 0x41, 0x41, 0x3E],
    "P": [0x7F, 0x09, 0x09, 0x09, 0x06],
    "Q": [0x3E, 0x41, 0x51, 0x21, 0x5E],
    "R": [0x7F, 0x09, 0x19, 0x29, 0x46],
    "S": [0x46, 0x49, 0x49, 0x49, 0x31],
    "T": [0x01, 0x01, 0x7F, 0x01, 0x01],
    "U": [0x3F, 0x40, 0x40, 0x40, 0x3F],
    "V": [0x1F, 0x20, 0x40, 0x20, 0x1F],
    "W": [0x3F, 0x40, 0x38, 0x40, 0x3F],
    "X": [0x63, 0x14, 0x08, 0x14, 0x63],
    "Y": [0x07, 0x08, 0x70, 0x08, 0x07],
    "Z": [0x61, 0x51, 0x49, 0x45, 0x43],
    "_": [0x40, 0x40, 0x40, 0x40, 0x40],
    "a": [0x20, 0x54, 0x54, 0x54, 0x78],
    "b": [0x7F, 0x48, 0x44, 0x44, 0x38],
    "c": [0x38, 0x44, 0x44, 0x44, 0x20],
    "d": [0x38, 0x44, 0x44, 0x48, 0x7F],
    "e": [0x38, 0x54, 0x54, 0x54, 0x18],
    "f": [0x08, 0x7E, 0x09, 0x01, 0x02],
    "g": [0x0C, 0x52, 0x52, 0x52, 0x3E],
    "h": [0x7F, 0x08, 0x04, 0x04, 0x78],
    "i": [0x00, 0x44, 0x7D, 0x40, 0x00],
    "j": [0x20, 0x40, 0x44, 0x3D, 0x00],
    "k": [0x7F, 0x10, 0x28, 0x44, 0x00],
    "l": [0x00, 0x41, 0x7F, 0x40, 0x00],
    "m": [0x7C, 0x04, 0x18, 0x04, 0x78],
    "n": [0x7C, 0x08, 0x04, 0x04, 0x78],
    "o": [0x38, 0x44, 0x44, 0x44, 0x38],
    "p": [0x7C, 0x14, 0x14, 0x14, 0x08],
    "q": [0x08, 0x14, 0x14, 0x18, 0x7C],
    "r": [0x7C, 0x08, 0x04, 0x04, 0x08],
    "s": [0x48, 0x54, 0x54, 0x54, 0x20],
    "t": [0x04, 0x3F, 0x44, 0x40, 0x20],
    "u": [0x3C, 0x40, 0x40, 0x20, 0x7C],
    "v": [0x1C, 0x20, 0x40, 0x20, 0x1C],
    "w": [0x3C, 0x40, 0x30, 0x40, 0x3C],
    "x": [0x44, 0x28, 0x10, 0x28, 0x44],
    "y": [0x0C, 0x50, 0x50, 0x50, 0x3C],
    "z": [0x44, 0x64, 0x54, 0x4C, 0x44],
}


def _draw_text(buf: bytearray, x: int, y: int, text: str, invert: bool = False) -> None:
    for idx, ch in enumerate(text):
        gx = x + idx * 6
        if gx + 5 >= DISPLAY_W:
            break
        glyph = _FONT5X7.get(ch, _FONT5X7["?"])
        for col_i, col_bits in enumerate(glyph):
            px = gx + col_i
            for bit in range(7):
                py = y + bit
                if 0 <= py < DISPLAY_H:
                    on = bool(col_bits & (1 << bit))
                    if invert:
                        on = not on
                    page = py >> 3
                    mask = 1 << (py & 7)
                    offset = page * DISPLAY_W + px
                    if on:
                        buf[offset] |= mask
                    else:
                        buf[offset] &= (~mask & 0xFF)


def _fill_rect(buf: bytearray, x: int, y: int, w: int, h: int, on: bool = True) -> None:
    for py in range(max(0, y), min(DISPLAY_H, y + h)):
        page = py >> 3
        mask = 1 << (py & 7)
        row_base = page * DISPLAY_W
        for px in range(max(0, x), min(DISPLAY_W, x + w)):
            if on:
                buf[row_base + px] |= mask
            else:
                buf[row_base + px] &= (~mask & 0xFF)


class MockNodbookDevice:
    """In-memory Python mirror of Nodbook UI for hardware-free simulator testing."""

    def __init__(self) -> None:
        self.notes = [
            "Welcome to Nodbook!",
            "Startup idea: draft the pitch deck",
            "Research: update paper reading list",
        ]
        self.screen = "LIST"
        self.sel = 0
        self.scroll = 0
        self.cols = 21
        self.visible = 5

    def handle_key(self, key: str) -> None:
        if key not in VALID_KEYS:
            return
        if self.screen == "LIST":
            if key == "UP":
                self.sel = max(0, self.sel - 1)
            elif key == "DOWN" and self.notes:
                self.sel = min(len(self.notes) - 1, self.sel + 1)
            elif key == "SELECT" and self.notes:
                self.screen = "READ"
                self.scroll = 0
            elif key == "BACK":
                self.screen = "STATUS"
        elif self.screen == "READ":
            if key == "UP":
                self.scroll = max(0, self.scroll - 1)
            elif key == "DOWN" and self.notes:
                total = max(1, (len(self.notes[self.sel]) + self.cols - 1) // self.cols)
                self.scroll = min(max(0, total - self.visible), self.scroll + 1)
            elif key == "SELECT" and self.notes:
                self.screen = "CONFIRM"
            elif key == "BACK":
                self.screen = "LIST"
        elif self.screen == "CONFIRM":
            if key == "SELECT" and self.notes:
                self.notes.pop(self.sel)
                self.sel = max(0, min(self.sel, len(self.notes) - 1))
                self.screen = "LIST"
            elif key == "BACK":
                self.screen = "READ"
        elif self.screen == "STATUS":
            if key in ("BACK", "SELECT"):
                self.screen = "LIST"

    def ingest_ble(self, text: str) -> str:
        msg = text.strip()
        if not msg:
            return ""
        if msg == "CLEAR":
            self.notes.clear()
            self.sel = 0
            self.screen = "LIST"
            return "All notes cleared"
        if msg.startswith("NOTE:"):
            body = msg[5:].split("|", 1)[-1].strip()
            if body:
                self.notes.append(body)
                return f"Note added ({len(self.notes)})"
            return ""
        self.notes.append(msg)
        return f"Note added ({len(self.notes)})"

    def render_hex(self) -> str:
        buf = bytearray(DISPLAY_W * DISPLAY_H // 8)
        _fill_rect(buf, 0, 0, DISPLAY_W, 11, True)

        if self.screen == "LIST":
            _draw_text(buf, 2, 2, f"Nodbook ({len(self.notes)}) MOCK", invert=True)
            if not self.notes:
                _draw_text(buf, 0, 14, "No notes yet.")
                _draw_text(buf, 0, 24, "Use Sim BLE input.")
            else:
                top = max(0, min(self.sel - 2, len(self.notes) - self.visible))
                for i in range(self.visible):
                    idx = top + i
                    if idx >= len(self.notes):
                        break
                    prefix = ">" if idx == self.sel else " "
                    _draw_text(buf, 0, 14 + i * 10, (prefix + self.notes[idx])[: self.cols])
        elif self.screen == "READ":
            _draw_text(buf, 2, 2, f"Note {self.sel + 1}/{len(self.notes)}", invert=True)
            body = self.notes[self.sel]
            lines = [body[j : j + self.cols] for j in range(0, len(body), self.cols)] or [""]
            for i in range(self.visible):
                li = self.scroll + i
                if li >= len(lines):
                    break
                _draw_text(buf, 0, 14 + i * 10, lines[li])
        elif self.screen == "CONFIRM":
            _draw_text(buf, 2, 2, "Delete Note?", invert=True)
            _draw_text(buf, 0, 24, "SELECT: Delete")
            _draw_text(buf, 0, 34, "BACK:   Cancel")
        else:
            _draw_text(buf, 2, 2, "Device Status", invert=True)
            _draw_text(buf, 0, 14, "Mode:  Mock PC")
            _draw_text(buf, 0, 24, f"Notes: {len(self.notes)}")
            _draw_text(buf, 0, 54, "BACK: Return")

        return buf.hex()


def detect_serial_port(requested: str = "auto") -> str:
    if requested and requested.lower() != "auto":
        return requested
    try:
        from serial.tools import list_ports

        ports = list(list_ports.comports())
        for p in ports:
            if p.vid == 0x239A or "adafruit" in (p.manufacturer or "").lower():
                return p.device
        for p in ports:
            if "usb serial" in (p.description or "").lower():
                return p.device
        if ports:
            return ports[0].device
    except Exception:
        pass
    return "COM5" if os.name == "nt" else "/dev/ttyACM0"


def parse_serial_line(line: str):
    stripped = line.strip()
    if not stripped:
        return None
    if stripped.startswith("FRAME:"):
        return ("frame", stripped[6:])
    return ("log", stripped)


class SimulatorState:
    def __init__(self, port: str, mock: bool = False, rust_host: bool = False) -> None:
        self.port = port
        self.mock = mock
        self.rust_host = rust_host
        self.clients: list[queue.Queue] = []
        self.clients_lock = threading.Lock()
        self.last_frame: str | None = None
        self.frame_count = 0
        self.ser = None
        self.ser_lock = threading.Lock()
        self.host_proc = None
        self.host_lock = threading.Lock()
        self.mock_device = MockNodbookDevice() if (mock and not rust_host) else None
        if rust_host:
            self.status_text = "starting Rust nodbook-sim-host..."
        elif mock:
            self.status_text = "mock mode (no board)"
        else:
            self.status_text = f"connecting to {port}..."
        if self.mock_device:
            self.last_frame = self.mock_device.render_hex()
            self.frame_count = 1

    def broadcast(self, msg: dict) -> None:
        if msg.get("t") == "status":
            self.status_text = str(msg.get("d", ""))
        payload = json.dumps(msg)
        with state_clients_lock(self):
            for q in self.clients:
                q.put(payload)

    def _write_host_line(self, line: str) -> bool:
        with self.host_lock:
            if self.host_proc and self.host_proc.stdin and self.host_proc.poll() is None:
                try:
                    self.host_proc.stdin.write(line)
                    self.host_proc.stdin.flush()
                    return True
                except Exception:
                    return False
        return False

    def send_key(self, key: str) -> bool:
        if key not in VALID_KEYS:
            return False
        if self.rust_host:
            return self._write_host_line(f"KEY:{key}\n")
        if self.mock_device:
            self.mock_device.handle_key(key)
            self.last_frame = self.mock_device.render_hex()
            self.frame_count += 1
            self.broadcast({"t": "frame", "d": self.last_frame})
            return True
        with self.ser_lock:
            if self.ser:
                try:
                    self.ser.write(f"KEY:{key}\n".encode())
                    return True
                except Exception:
                    return False
        return False

    def send_ble(self, text: str) -> bool:
        cleaned = text.replace("\r", " ").replace("\n", " ").strip()
        if not cleaned:
            return False
        if self.rust_host:
            return self._write_host_line(f"SIMBLE:{cleaned}\n")
        if self.mock_device:
            log_msg = self.mock_device.ingest_ble(cleaned)
            if log_msg:
                self.broadcast({"t": "log", "d": f"[MOCK BLE] {log_msg}"})
            self.last_frame = self.mock_device.render_hex()
            self.frame_count += 1
            self.broadcast({"t": "frame", "d": self.last_frame})
            return True
        with self.ser_lock:
            if self.ser:
                try:
                    self.ser.write(f"SIMBLE:{cleaned}\n".encode())
                    return True
                except Exception:
                    return False
        return False


def state_clients_lock(state: SimulatorState):
    return state.clients_lock


def rust_host_loop(state: SimulatorState) -> None:
    repo_root = os.path.dirname(HERE)
    try:
        proc = subprocess.Popen(
            ["cargo", "run", "-q", "-p", "nodbook-sim-host"],
            cwd=repo_root,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            bufsize=1,
        )
    except FileNotFoundError:
        state.broadcast({"t": "status", "d": "cargo not found (install Rust via rustup) or use --mock"})
        return

    with state.host_lock:
        state.host_proc = proc
    state.broadcast({"t": "status", "d": "connected: Rust nodbook-sim-host"})

    assert proc.stdout is not None
    for raw in proc.stdout:
        parsed = parse_serial_line(raw)
        if not parsed:
            continue
        kind, data = parsed
        if kind == "frame":
            state.last_frame = data
            state.frame_count += 1
        state.broadcast({"t": kind, "d": data})

    code = proc.wait()
    state.broadcast({"t": "status", "d": f"Rust host exited ({code})"})


def serial_loop(state: SimulatorState, requested_port: str) -> None:
    try:
        import serial
    except ImportError:
        state.broadcast({"t": "status", "d": "pyserial not installed (run: pip install -r requirements.txt) or use --mock"})
        return

    while True:
        port = detect_serial_port(requested_port)
        state.port = port
        try:
            s = serial.Serial(port, 115200, timeout=0.2)
            s.dtr = True
            with state.ser_lock:
                state.ser = s
            state.broadcast({"t": "status", "d": f"connected: {port}"})
            while True:
                raw = s.readline().decode("utf-8", "replace")
                parsed = parse_serial_line(raw)
                if not parsed:
                    continue
                kind, data = parsed
                if kind == "frame":
                    state.last_frame = data
                    state.frame_count += 1
                state.broadcast({"t": kind, "d": data})
        except Exception as exc:
            with state.ser_lock:
                state.ser = None
            state.broadcast({"t": "status", "d": f"disconnected from {port} ({exc}). retrying..."})
            time.sleep(1.0)


def make_handler(state: SimulatorState):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def _send_json(self, code: int, payload: dict) -> None:
            body = json.dumps(payload).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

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
            elif path == "/health":
                with state.clients_lock:
                    num_clients = len(state.clients)
                self._send_json(
                    200,
                    {
                        "status": state.status_text,
                        "mode": "rust-host" if state.rust_host else ("mock" if state.mock else "serial"),
                        "port": state.port,
                        "clients": num_clients,
                        "frames": state.frame_count,
                    },
                )
            elif path == "/events":
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.send_header("Cache-Control", "no-cache")
                self.end_headers()
                q: queue.Queue = queue.Queue()
                with state.clients_lock:
                    state.clients.append(q)
                q.put(json.dumps({"t": "status", "d": state.status_text}))
                if state.last_frame:
                    q.put(json.dumps({"t": "frame", "d": state.last_frame}))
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
                    with state.clients_lock:
                        if q in state.clients:
                            state.clients.remove(q)
            else:
                self.send_error(404)

        def do_POST(self):
            u = urlparse(self.path)
            if u.path == "/key":
                k = parse_qs(u.query).get("k", [""])[0]
                ok = state.send_key(k)
                self.send_response(204 if ok else 400)
                self.end_headers()
            elif u.path == "/ble":
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(min(length, 4096)).decode("utf-8", "replace")
                try:
                    text = json.loads(raw).get("text", "")
                except Exception:
                    text = raw
                ok = state.send_ble(text)
                self._send_json(200 if ok else 400, {"ok": ok})
            else:
                self.send_error(404)

    return Handler


class SimulatorServer(ThreadingHTTPServer):
    daemon_threads = True


def main() -> None:
    parser = argparse.ArgumentParser(description="Nodbook 128x64 Virtual OLED Simulator")
    parser.add_argument("port", nargs="?", default="auto", help="Serial port (e.g. COM5) or 'auto'")
    parser.add_argument("--http-port", type=int, default=8765, help="HTTP server port")
    parser.add_argument("--mock", action="store_true", help="Run without hardware using in-Python mock device")
    parser.add_argument("--rust-host", action="store_true", help="Run without hardware using Rust nodbook-sim-host")
    args = parser.parse_args()

    resolved_port = "RUST-HOST" if args.rust_host else ("MOCK" if args.mock else detect_serial_port(args.port))
    state = SimulatorState(port=resolved_port, mock=args.mock, rust_host=args.rust_host)
    if args.rust_host:
        threading.Thread(target=rust_host_loop, args=(state,), daemon=True).start()
    elif not args.mock:
        threading.Thread(target=serial_loop, args=(state, args.port), daemon=True).start()

    mode_label = "rust-host" if args.rust_host else ("mock" if args.mock else resolved_port)
    print(f"Nodbook simulator: http://localhost:{args.http_port}  (mode={mode_label})")
    SimulatorServer(("127.0.0.1", args.http_port), make_handler(state)).serve_forever()


if __name__ == "__main__":
    main()
