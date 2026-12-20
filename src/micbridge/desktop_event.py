from __future__ import annotations

import json
import socket
from dataclasses import dataclass
from typing import Any


PROTOCOL_VERSION = 1


@dataclass(frozen=True)
class DesktopMessage:
    kind: str
    payload: dict[str, Any]

    def encode(self) -> bytes:
        body = {"version": PROTOCOL_VERSION, "kind": self.kind, "payload": self.payload}
        return (json.dumps(body, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")

    @classmethod
    def decode(cls, line: bytes | str) -> "DesktopMessage":
        body = json.loads(line)
        if body.get("version") != PROTOCOL_VERSION:
            raise ValueError(
                f"unsupported desktop protocol version: {body.get('version')}"
            )
        if not isinstance(body.get("kind"), str) or not isinstance(body.get("payload"), dict):
            raise ValueError("invalid desktop message envelope")
        return cls(body["kind"], body["payload"])


def create_surface(
    surface_id: int,
    app_id: str,
    title: str,
    width: int,
    height: int,
) -> DesktopMessage:
    if not app_id:
        raise ValueError("app_id must not be empty")
    if not title:
        raise ValueError("title must not be empty")
    if width <= 0 or height <= 0:
        raise ValueError("surface dimensions must be greater than zero")
    return DesktopMessage(
        "create_surface",
        {
            "id": surface_id,
            "app_id": app_id,
            "title": title,
            "width": width,
            "height": height,
        },
    )


def configure_surface(surface_id: int, width: int, height: int) -> DesktopMessage:
    if width <= 0 or height <= 0:
        raise ValueError("surface dimensions must be greater than zero")
    return DesktopMessage(
        "configure_surface",
        {"id": surface_id, "width": width, "height": height},
    )


def close_surface(surface_id: int) -> DesktopMessage:
    return DesktopMessage("close_surface", {"id": surface_id})


def clipboard_offer(mime_types: list[str]) -> DesktopMessage:
    if not mime_types or any(not mime for mime in mime_types):
        raise ValueError("clipboard offer must contain MIME types")
    return DesktopMessage("clipboard_offer", {"mime_types": mime_types})


def clipboard_data(mime_type: str, data: bytes) -> DesktopMessage:
    if not mime_type:
        raise ValueError("clipboard MIME type must not be empty")
    import base64

    return DesktopMessage(
        "clipboard_data",
        {"mime_type": mime_type, "data": base64.b64encode(data).decode("ascii")},
    )


def drop_files(uris: list[str]) -> DesktopMessage:
    if not uris or any(not uri.startswith("file://") for uri in uris):
        raise ValueError("drop payload must contain file URIs")
    return DesktopMessage("drop_files", {"uris": uris})


class DesktopClient:
    def __init__(self, socket_path: str, timeout: float = 2.0) -> None:
        self.socket_path = socket_path
        self.timeout = timeout

    def send(self, message: DesktopMessage) -> None:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
            connection.settimeout(self.timeout)
            connection.connect(self.socket_path)
            connection.sendall(message.encode())

    def send_create_surface(
        self,
        surface_id: int,
        app_id: str,
        title: str,
        width: int,
        height: int,
    ) -> None:
        self.send(create_surface(surface_id, app_id, title, width, height))

    def send_configure_surface(self, surface_id: int, width: int, height: int) -> None:
        self.send(configure_surface(surface_id, width, height))

    def send_close_surface(self, surface_id: int) -> None:
        self.send(close_surface(surface_id))

    def send_clipboard_offer(self, mime_types: list[str]) -> None:
        self.send(clipboard_offer(mime_types))

    def send_clipboard_data(self, mime_type: str, data: bytes) -> None:
        self.send(clipboard_data(mime_type, data))

    def send_drop_files(self, uris: list[str]) -> None:
        self.send(drop_files(uris))
