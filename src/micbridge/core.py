from __future__ import annotations

import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol
from urllib.parse import quote


class Runtime(Protocol):
    def launch(self, package: str, uri: str | None = None) -> None: ...


class MicAndroidRuntime:
    """Adapter for the self-owned mic-androidpc-runtime executable."""

    def __init__(self, executable: str = "mic-androidpc-runtime") -> None:
        self.executable = executable

    def launch(self, package: str, uri: str | None = None) -> None:
        if uri is None:
            command = [self.executable, "launch", "--package", package]
        else:
            command = [self.executable, "open", "--package", package, "--uri", uri]
        subprocess.run(command, check=True)

    def configure_gapps(self, enabled: bool) -> None:
        """Synchronize the host setting with a running self-owned runtime."""
        subprocess.run(
            [self.executable, "configure", "--gapps", "on" if enabled else "off"],
            check=True,
        )

    def avd_plan(
        self,
        package_dir: Path,
        qemu: str,
        data_dir: Path,
        shared_dir: Path,
        memory_mb: int,
        cpus: int,
    ) -> str:
        """Generate a QEMU/KVM launch plan for an AVD package without starting it."""
        command = [
            self.executable,
            "avd-plan",
            "--package-dir",
            str(package_dir),
            "--qemu",
            qemu,
            "--data-dir",
            str(data_dir),
            "--shared-dir",
            str(shared_dir),
            "--memory-mb",
            str(memory_mb),
            "--cpus",
            str(cpus),
        ]
        result = subprocess.run(command, capture_output=True, text=True, check=True)
        return result.stdout.strip()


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

    def avd_plan(
        self,
        package_dir: Path,
        qemu: str,
        data_dir: Path,
        shared_dir: Path,
        memory_mb: int,
        cpus: int,
    ) -> str:
        return self.runtime.avd_plan(package_dir, qemu, data_dir, shared_dir, memory_mb, cpus)
