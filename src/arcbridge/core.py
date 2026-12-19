from __future__ import annotations

import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol
from urllib.parse import quote


class Runtime(Protocol):
    def launch(self, package: str, uri: str | None = None) -> None: ...


class WaydroidRuntime:
    """Waydroid adapter. The rest of the application does not depend on CLI details."""

    def __init__(self, executable: str = "waydroid") -> None:
        self.executable = executable

    def launch(self, package: str, uri: str | None = None) -> None:
        if uri is None:
            command = [self.executable, "app", "launch", package]
        else:
            # Android's VIEW intent lets compatible activities open the shared file.
            command = [
                self.executable,
                "shell",
                "am",
                "start",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                uri,
                "-p",
                package,
            ]
        subprocess.run(command, check=True)


@dataclass(frozen=True)
class OpenResult:
    source: Path
    shared_path: Path
    uri: str
    package: str


class SharedFiles:
    """Copies host files into the Android-visible shared directory."""

    def __init__(self, root: Path) -> None:
        self.root = root.expanduser().resolve()

    def copy_in(self, source: Path) -> Path:
        source = source.expanduser().resolve()
        if not source.is_file():
            raise FileNotFoundError(f"not a regular file: {source}")
        self.root.mkdir(parents=True, exist_ok=True)
        target = self.root / source.name
        counter = 1
        while target.exists():
            target = self.root / f"{source.stem} ({counter}){source.suffix}"
            counter += 1
        shutil.copy2(source, target)
        return target

    @staticmethod
    def uri(path: Path) -> str:
        return "file://" + quote(str(path), safe="/")


class Bridge:
    def __init__(self, runtime: Runtime, shared: SharedFiles) -> None:
        self.runtime = runtime
        self.shared = shared

    def open_file(self, package: str, source: Path) -> OpenResult:
        shared_path = self.shared.copy_in(source)
        uri = self.shared.uri(shared_path)
        self.runtime.launch(package, uri)
        return OpenResult(source.resolve(), shared_path, uri, package)

    def open_files(self, package: str, sources: list[Path]) -> list[OpenResult]:
        if not sources:
            raise ValueError("at least one file is required")
        return [self.open_file(package, source) for source in sources]

    def launch(self, package: str) -> None:
        self.runtime.launch(package)
