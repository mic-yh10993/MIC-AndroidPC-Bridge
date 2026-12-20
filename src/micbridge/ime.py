from __future__ import annotations

import json
import socket
from dataclasses import dataclass
from typing import Any


PROTOCOL_VERSION = 1


@dataclass(frozen=True)
class ImeMessage:
    kind: str
    payload: dict[str, Any]

    def encode(self) -> bytes:
        body = {"version": PROTOCOL_VERSION, "kind": self.kind, "payload": self.payload}
        return (json.dumps(body, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")

    @classmethod
    def decode(cls, line: bytes | str) -> "ImeMessage":
        body = json.loads(line)
        if body.get("version") != PROTOCOL_VERSION:
            raise ValueError(f"unsupported IME protocol version: {body.get('version')}")
        if not isinstance(body.get("kind"), str) or not isinstance(body.get("payload"), dict):
            raise ValueError("invalid IME message envelope")
        return cls(body["kind"], body["payload"])


def commit_text(text: str) -> ImeMessage:
    if not text:
        raise ValueError("text must not be empty")
    return ImeMessage("commit_text", {"text": text})


def key_event(key: str, pressed: bool, modifiers: tuple[str, ...] = ()) -> ImeMessage:
    if not key:
        raise ValueError("key must not be empty")
    return ImeMessage("key_event", {"key": key, "pressed": pressed, "modifiers": list(modifiers)})


def focus_changed(focused: bool) -> ImeMessage:
    return ImeMessage("focus_changed", {"focused": focused})


def cursor_rect(x: int, y: int, width: int, height: int) -> ImeMessage:
    if min(width, height) < 0:
        raise ValueError("cursor dimensions must not be negative")
    return ImeMessage("cursor_rect", {"x": x, "y": y, "width": width, "height": height})


class ImeClient:
    def __init__(self, socket_path: str, timeout: float = 2.0) -> None:
        self.socket_path = socket_path
        self.timeout = timeout

    def send(self, message: ImeMessage) -> None:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
            connection.settimeout(self.timeout)
            connection.connect(self.socket_path)
            connection.sendall(message.encode())

    def send_focus_changed(self, focused: bool) -> None:
        self.send(focus_changed(focused))

    def send_cursor_rect(self, x: int, y: int, width: int, height: int) -> None:
        self.send(cursor_rect(x, y, width, height))
