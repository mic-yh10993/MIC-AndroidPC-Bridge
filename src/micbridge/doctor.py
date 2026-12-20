from __future__ import annotations

import json
import os
import shutil
import subprocess
from dataclasses import asdict, dataclass
from pathlib import Path


@dataclass(frozen=True)
class Check:
    name: str
    ok: bool
    detail: str
    required: bool = True


@dataclass(frozen=True)
class DoctorReport:
    checks: tuple[Check, ...]

    @property
    def ok(self) -> bool:
        return all(check.ok for check in self.checks if check.required)

    def to_json(self) -> str:
        return json.dumps(
            {"ok": self.ok, "checks": [asdict(check) for check in self.checks]},
            ensure_ascii=False,
            indent=2,
        )


def _command_check(name: str, command: str, required: bool = True) -> Check:
    location = shutil.which(command)
    if location:
        return Check(name, True, location, required)
    return Check(name, False, f"{command} not found", required)


def collect(shared_dir: Path) -> DoctorReport:
    checks = [
        _command_check("mic-androidpc-runtime", "mic-androidpc-runtime"),
        _command_check("mic-androidpc-bridge", "mic-androidpc-bridge", required=False),
        _command_check("desktop database updater", "update-desktop-database", required=False),
        Check(
            "wayland session",
            bool(os.environ.get("WAYLAND_DISPLAY")),
            os.environ.get("WAYLAND_DISPLAY", "WAYLAND_DISPLAY is not set"),
            required=False,
        ),
        Check(
            "shared directory",
            shared_dir.expanduser().is_dir() or _can_create(shared_dir),
            str(shared_dir.expanduser()),
        ),
        Check(
            "applications directory",
            _can_create(Path("~/.local/share/applications")),
            str(Path("~/.local/share/applications").expanduser()),
        ),
        _command_check("qemu-system-x86_64", "qemu-system-x86_64", required=False),
        _command_check("adb", "adb", required=False),
        Check(
            "kvm device",
            Path("/dev/kvm").exists() and os.access("/dev/kvm", os.R_OK | os.W_OK),
            "/dev/kvm",
            required=False,
        ),
    ]
    return DoctorReport(tuple(checks))


def _can_create(path: Path) -> bool:
    path = path.expanduser()
    if path.is_dir():
        return os.access(path, os.W_OK)
    try:
        path.mkdir(parents=True, exist_ok=True)
        return os.access(path, os.W_OK)
    except OSError:
        return False


def runtime_status() -> Check:
    executable = shutil.which("mic-androidpc-runtime")
    if not executable:
        return Check("mic-androidpc-runtime", False, "mic-androidpc-runtime not found")
    try:
        result = subprocess.run(
            [executable, "status", "--json"], capture_output=True, text=True, timeout=10, check=False
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        return Check("mic-androidpc-runtime", False, str(error))
    detail = (result.stdout or result.stderr).strip() or f"exit code {result.returncode}"
    return Check("mic-androidpc-runtime status", result.returncode == 0, detail)
