import json
import socket
import threading
import unittest

from micbridge.desktop_event import (
    DesktopClient,
    DesktopMessage,
    clipboard_data,
    clipboard_offer,
    close_surface,
    configure_surface,
    create_surface,
    drop_files,
)


class DesktopProtocolTests(unittest.TestCase):
    def test_round_trip_preserves_surface_fields(self):
        message = create_surface(1, "com.example.editor", "Editor", 1024, 768)
        decoded = DesktopMessage.decode(message.encode())
        self.assertEqual(decoded.kind, "create_surface")
        self.assertEqual(decoded.payload["id"], 1)
        self.assertEqual(decoded.payload["app_id"], "com.example.editor")
        self.assertEqual(decoded.payload["title"], "Editor")
        self.assertEqual(decoded.payload["width"], 1024)
        self.assertEqual(decoded.payload["height"], 768)

    def test_rejects_unknown_version(self):
        body = {"version": 2, "kind": "create_surface", "payload": {}}
        with self.assertRaises(ValueError):
            DesktopMessage.decode(json.dumps(body))

    def test_helpers_validate_payload(self):
        with self.assertRaises(ValueError):
            create_surface(1, "", "Title", 100, 100)
        with self.assertRaises(ValueError):
            create_surface(1, "app", "", 100, 100)
        with self.assertRaises(ValueError):
            create_surface(1, "app", "Title", 0, 100)
        with self.assertRaises(ValueError):
            create_surface(1, "app", "Title", 100, 0)
        with self.assertRaises(ValueError):
            configure_surface(1, 0, 100)
        with self.assertRaises(ValueError):
            clipboard_offer([])
        with self.assertRaises(ValueError):
            clipboard_offer(["text/plain", ""])
        with self.assertRaises(ValueError):
            clipboard_data("", b"x")
        with self.assertRaises(ValueError):
            drop_files(["https://example.invalid/a"])
        with self.assertRaises(ValueError):
            drop_files([])

    def test_client_sends_one_json_line(self):
        server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        path = "/tmp/mic-androidpc-bridge-desktop-test.sock"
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
            DesktopClient(path).send_create_surface(1, "com.example.editor", "Editor", 800, 600)
            thread.join(timeout=2)
            decoded = DesktopMessage.decode(received[0])
            self.assertEqual(decoded.kind, "create_surface")
            self.assertEqual(decoded.payload["width"], 800)
        finally:
            server.close()
            import os

            try:
                os.unlink(path)
            except FileNotFoundError:
                pass

    def _run_multi_message_test(self, path: str, client_calls, expected_kinds: list[str]) -> None:
        server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            server.bind(path)
            server.listen(5)
            received: list[bytes] = []
            stop = False

            def receive():
                nonlocal stop
                while not stop:
                    try:
                        connection, _ = server.accept()
                    except OSError:
                        break
                    with connection:
                        data = connection.recv(4096)
                        if data:
                            received.append(data)

            thread = threading.Thread(target=receive, daemon=True)
            thread.start()

            client = DesktopClient(path)
            for call in client_calls:
                call(client)

            # Wait for all messages to arrive.
            deadline = __import__("time").time() + 2
            while len(received) < len(expected_kinds) and __import__("time").time() < deadline:
                __import__("time").sleep(0.05)
            stop = True
            thread.join(timeout=2)
            self.assertEqual(len(received), len(expected_kinds))
            kinds = [DesktopMessage.decode(chunk).kind for chunk in received]
            self.assertEqual(kinds, expected_kinds)
        finally:
            server.close()
            import os

            try:
                os.unlink(path)
            except FileNotFoundError:
                pass

    def test_send_configure_and_close(self):
        path = "/tmp/mic-androidpc-bridge-desktop-configure-test.sock"
        self._run_multi_message_test(
            path,
            [
                lambda client: client.send_configure_surface(1, 1280, 720),
                lambda client: client.send_close_surface(1),
            ],
            ["configure_surface", "close_surface"],
        )

    def test_send_clipboard_and_drop(self):
        path = "/tmp/mic-androidpc-bridge-desktop-clipboard-test.sock"
        self._run_multi_message_test(
            path,
            [
                lambda client: client.send_clipboard_offer(["text/plain", "image/png"]),
                lambda client: client.send_clipboard_data("text/plain", b"hello"),
                lambda client: client.send_drop_files(["file:///tmp/example.txt"]),
            ],
            ["clipboard_offer", "clipboard_data", "drop_files"],
        )


if __name__ == "__main__":
    unittest.main()
