import json
import os
import sys
import threading
import unittest
import urllib.request

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "tools")))
import sim_server  # noqa: E402


class TestSimServer(unittest.TestCase):
    def test_parse_serial_line(self):
        self.assertIsNone(sim_server.parse_serial_line("   \r\n"))
        self.assertEqual(sim_server.parse_serial_line("FRAME:abcd\n"), ("frame", "abcd"))
        self.assertEqual(sim_server.parse_serial_line("[INFO] ready\n"), ("log", "[INFO] ready"))

    def test_mock_device_navigation_and_render(self):
        dev = sim_server.MockNodbookDevice()
        self.assertEqual(len(dev.notes), 3)
        hex_frame = dev.render_hex()
        self.assertEqual(len(hex_frame), 2048)

        dev.handle_key("DOWN")
        self.assertEqual(dev.sel, 1)
        dev.handle_key("SELECT")
        self.assertEqual(dev.screen, "READ")
        dev.handle_key("SELECT")
        self.assertEqual(dev.screen, "CONFIRM")
        dev.handle_key("SELECT")
        self.assertEqual(dev.screen, "LIST")
        self.assertEqual(len(dev.notes), 2)

        dev.ingest_ble("NOTE:Test|Hello world")
        self.assertEqual(len(dev.notes), 3)
        dev.ingest_ble("CLEAR")
        self.assertEqual(len(dev.notes), 0)

    def test_http_endpoints_in_mock_mode(self):
        state = sim_server.SimulatorState(port="MOCK", mock=True)
        server = sim_server.SimulatorServer(("127.0.0.1", 0), sim_server.make_handler(state))
        port = server.server_address[1]
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/health") as resp:
                self.assertEqual(resp.status, 200)
                health = json.loads(resp.read().decode("utf-8"))
                self.assertEqual(health["mode"], "mock")
                self.assertGreaterEqual(health["frames"], 1)

            req_key = urllib.request.Request(f"http://127.0.0.1:{port}/key?k=DOWN", method="POST")
            with urllib.request.urlopen(req_key) as resp:
                self.assertEqual(resp.status, 204)

            req_ble = urllib.request.Request(
                f"http://127.0.0.1:{port}/ble",
                data=json.dumps({"text": "Automated note"}).encode("utf-8"),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with urllib.request.urlopen(req_ble) as resp:
                self.assertEqual(resp.status, 200)
                body = json.loads(resp.read().decode("utf-8"))
                self.assertTrue(body["ok"])
            self.assertEqual(len(state.mock_device.notes), 4)
        finally:
            server.shutdown()
            server.server_close()

    def test_rust_host_state_initialization(self):
        state = sim_server.SimulatorState(port="RUST-HOST", rust_host=True)
        self.assertTrue(state.rust_host)
        self.assertIsNone(state.mock_device)
        self.assertFalse(state.send_key("UP"))
        self.assertFalse(state.send_ble("   "))


if __name__ == "__main__":
    unittest.main()
