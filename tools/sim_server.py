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
