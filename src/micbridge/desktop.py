from __future__ import annotations

import os
import re
import shutil
from dataclasses import dataclass
from pathlib import Path


_PACKAGE_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_.]+$")
_MIME_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9!#$&^_.+\-]*/[A-Za-z0-9][A-Za-z0-9!#$&^_.+\-]*$")


def _desktop_quote(value: str) -> str:
    """Quote one value for the freedesktop Exec key, without invoking a shell."""
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"').replace("`", "\\`").replace("$", "\\$") + '"'


@dataclass(frozen=True)
class DesktopApp:
    package: str
    mime_types: tuple[str, ...]
    name: str | None = None
    desktop_id: str | None = None
    executable: str = "mic-androidpc-bridge"
    shared_dir: Path | None = None

    def __post_init__(self) -> None:
        if not _PACKAGE_RE.fullmatch(self.package):
            raise ValueError(f"invalid Android package: {self.package}")
        if not self.mime_types:
            raise ValueError("at least one MIME type is required")
        invalid = [mime for mime in self.mime_types if not _MIME_RE.fullmatch(mime)]
        if invalid:
            raise ValueError(f"invalid MIME type(s): {', '.join(invalid)}")

    @property
    def id(self) -> str:
        return self.desktop_id or f"mic-androidpc-bridge-{self.package}"

    @property
    def display_name(self) -> str:
        return self.name or f"Android: {self.package}"

    def render(self) -> str:
        command = [self.executable]
        if self.shared_dir is not None:
            command += ["--shared-dir", _desktop_quote(str(self.shared_dir.expanduser()))]
        command += ["open", self.package, "%f"]
        exec_line = " ".join(command)
        mime_line = ";".join(self.mime_types) + ";"
        return (
            "[Desktop Entry]\n"
            "Type=Application\n"
            f"Name={self.display_name}\n"
            f"Exec={exec_line}\n"
            "Terminal=false\n"
            "NoDisplay=false\n"
            f"MimeType={mime_line}\n"
            "Categories=Utility;\n"
        )


class DesktopRegistry:
    def __init__(self, directory: Path | None = None) -> None:
        self.directory = (directory or Path("~/.local/share/applications")).expanduser().resolve()

    def path_for(self, app: DesktopApp) -> Path:
        return self.directory / f"{app.id}.desktop"

    def install(self, app: DesktopApp) -> Path:
        self.directory.mkdir(parents=True, exist_ok=True)
        path = self.path_for(app)
        path.write_text(app.render(), encoding="utf-8")
        os.chmod(path, 0o644)
        return path

    def uninstall(self, app: DesktopApp) -> bool:
        path = self.path_for(app)
        try:
            path.unlink()
        except FileNotFoundError:
            return False
        return True

    def refresh(self) -> None:
        update_database = shutil.which("update-desktop-database")
        if update_database:
            import subprocess
            subprocess.run([update_database, str(self.directory)], check=False)
