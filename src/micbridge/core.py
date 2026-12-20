from __future__ import annotations

import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol
from urllib.parse import quote


class Runtime(Protocol):
    def launch(self, package: str, uri: str | None = None) -> None: ...
    def avd_plan(
        self,
        package_dir: Path,
        qemu: str,
        data_dir: Path,
        shared_dir: Path,
        memory_mb: int,
        cpus: int,
    ) -> str: ...
    def adb_list_packages(self) -> str: ...
    def adb_start_activity(self, package: str, activity: str) -> None: ...
    def adb_install(self, apk_path: Path) -> None: ...
    def adb_uninstall(self, package: str) -> None: ...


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

    def adb_serial(self) -> str:
        """Return the ADB serial used to reach the Android guest."""
        return "127.0.0.1:5555"

    def adb_command(self, args: list[str]) -> subprocess.CompletedProcess:
        """Run an adb command against the guest serial."""
        return subprocess.run(
            ["adb", "-s", self.adb_serial(), *args],
            capture_output=True,
            text=True,
            check=True,
        )

    def adb_list_packages(self) -> str:
        """List installed Android package names on the guest."""
        return self.adb_command(["shell", "pm", "list", "packages"]).stdout.strip()

    def adb_start_activity(self, package: str, activity: str) -> None:
        """Start an Android activity on the guest."""
        self.adb_command(["shell", "am", "start", "-n", f"{package}/{activity}"])

    def adb_install(self, apk_path: Path) -> None:
        """Install an APK on the guest."""
        self.adb_command(["install", str(apk_path)])

    def adb_uninstall(self, package: str) -> None:
        """Uninstall an Android package from the guest."""
        self.adb_command(["uninstall", package])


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

    def adb_list_packages(self) -> str:
        return self.runtime.adb_list_packages()

    def adb_start_activity(self, package: str, activity: str) -> None:
        self.runtime.adb_start_activity(package, activity)

    def adb_install(self, apk_path: Path) -> None:
        self.runtime.adb_install(apk_path)

    def adb_uninstall(self, package: str) -> None:
        self.runtime.adb_uninstall(package)
