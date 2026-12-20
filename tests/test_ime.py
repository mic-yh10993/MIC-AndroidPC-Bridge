import json
import socket
import threading
import unittest

from micbridge.ime import (
    ImeClient,
    ImeMessage,
    PROTOCOL_VERSION,
    commit_text,
    cursor_rect,
    focus_changed,
    key_event,
)


class ImeProtocolTests(unittest.TestCase):
    def test_round_trip_preserves_unicode_text(self):
        message = commit_text("你好，世界")
        decoded = ImeMessage.decode(message.encode())
        self.assertEqual(decoded.kind, "commit_text")
        self.assertEqual(decoded.payload["text"], "你好，世界")

    def test_rejects_unknown_version(self):
        body = {"version": PROTOCOL_VERSION + 1, "kind": "commit_text", "payload": {"text": "x"}}
        with self.assertRaises(ValueError):
            ImeMessage.decode(json.dumps(body))

    def test_helpers_validate_payload(self):
        with self.assertRaises(ValueError):
            commit_text("")
        with self.assertRaises(ValueError):
            key_event("", True)
        with self.assertRaises(ValueError):
            cursor_rect(0, 0, -1, 10)

    def test_client_sends_one_json_line(self):
        server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        path = "/tmp/mic-androidpc-bridge-ime-test.sock"
        try:
            server.bind(path)
            server.listen(1)
            received = []

            def receive():
                connection, _ = server.accept()
                with connection:
                    received.append(connection.recv(4096))

            thread = threading.Thread(target=receive)
            thread.start()
            ImeClient(path).send(key_event("Enter", True, ("CTRL",)))
            thread.join(timeout=2)
            decoded = ImeMessage.decode(received[0])
            self.assertEqual(decoded.kind, "key_event")
            self.assertEqual(decoded.payload["modifiers"], ["CTRL"])
        finally:
            server.close()
            import os
            try:
                os.unlink(path)
            except FileNotFoundError:
                pass

    def test_send_focus_changed(self):
        server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        path = "/tmp/mic-androidpc-bridge-ime-focus-test.sock"
        try:
            server.bind(path)
            server.listen(1)
            received = []

            def receive():
                connection, _ = server.accept()
                with connection:
                    received.append(connection.recv(4096))

            thread = threading.Thread(target=receive)
            thread.start()
            ImeClient(path).send_focus_changed(True)
            thread.join(timeout=2)
            decoded = ImeMessage.decode(received[0])
            self.assertEqual(decoded.kind, "focus_changed")
            self.assertTrue(decoded.payload["focused"])
        finally:
            server.close()
            import os
            try:
                os.unlink(path)
            except FileNotFoundError:
                pass

    def test_send_cursor_rect(self):
        server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        path = "/tmp/mic-androidpc-bridge-ime-cursor-test.sock"
        try:
            server.bind(path)
            server.listen(1)
            received = []

            def receive():
                connection, _ = server.accept()
                with connection:
                    received.append(connection.recv(4096))

            thread = threading.Thread(target=receive)
            thread.start()
            ImeClient(path).send_cursor_rect(100, 200, 20, 30)
            thread.join(timeout=2)
            decoded = ImeMessage.decode(received[0])
            self.assertEqual(decoded.kind, "cursor_rect")
            self.assertEqual(decoded.payload["x"], 100)
            self.assertEqual(decoded.payload["y"], 200)
            self.assertEqual(decoded.payload["width"], 20)
            self.assertEqual(decoded.payload["height"], 30)
        finally:
            server.close()
            import os
            try:
                os.unlink(path)
            except FileNotFoundError:
                pass


if __name__ == "__main__":
    unittest.main()
