import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import quote
from unittest.mock import patch

from micbridge.core import Bridge, SharedFiles


class FakeRuntime:
    def __init__(self):
        self.calls = []

    def launch(self, package: str, uri: str | None = None) -> None:
        self.calls.append((package, uri))

    def avd_plan(
        self,
        package_dir: Path,
        qemu: str,
        data_dir: Path,
        shared_dir: Path,
        memory_mb: int,
        cpus: int,
    ) -> str:
        self.calls.append(
            ("avd-plan", str(package_dir), qemu, str(data_dir), str(shared_dir), memory_mb, cpus)
        )
        return '{"images": {"system": "/path/system.img"}}'

    def adb_list_packages(self) -> str:
        self.calls.append(("adb-list-packages",))
        return "package:com.example.editor\npackage:com.example.viewer"

    def adb_start_activity(self, package: str, activity: str) -> None:
        self.calls.append(("adb-start-activity", package, activity))

    def adb_install(self, apk_path: Path) -> None:
        self.calls.append(("adb-install", str(apk_path)))

    def adb_uninstall(self, package: str) -> None:
        self.calls.append(("adb-uninstall", package))


class BridgeTests(unittest.TestCase):
    @patch("micbridge.core.subprocess.run")
    def test_runtime_open_targets_package_with_protocol_flags(self, run):
        from micbridge.core import MicAndroidRuntime

        MicAndroidRuntime().launch("com.example.editor", "file:///tmp/report.txt")

        run.assert_called_once_with(
            [
                "mic-androidpc-runtime",
                "open",
                "--package",
                "com.example.editor",
                "--uri",
                "file:///tmp/report.txt",
            ],
            check=True,
        )

    def test_open_file_copies_and_launches(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "报告 1.txt"
            source.write_text("hello", encoding="utf-8")
            runtime = FakeRuntime()
            bridge = Bridge(runtime, SharedFiles(root / "shared"))

            result = bridge.open_file("com.example.editor", source)

            self.assertEqual(result.shared_path.read_text(encoding="utf-8"), "hello")
            self.assertEqual(
                result.uri,
                "file://" + quote(str(result.shared_path), safe="/"),
            )
            self.assertEqual(runtime.calls, [("com.example.editor", result.uri)])

    def test_missing_source_is_rejected_before_launch(self):
        with TemporaryDirectory() as directory:
            runtime = FakeRuntime()
            bridge = Bridge( runtime, SharedFiles(Path(directory) / "shared"))

            with self.assertRaises(FileNotFoundError):
                bridge.open_file("com.example.editor", Path(directory) / "missing.txt")

            self.assertEqual(runtime.calls, [])

    def test_duplicate_names_are_not_overwritten(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            first = root / "one" / "report.txt"
            second = root / "two" / "report.txt"
            first.parent.mkdir()
            second.parent.mkdir()
            first.write_text("first", encoding="utf-8")
            second.write_text("second", encoding="utf-8")
            shared = SharedFiles(root / "shared")

            first_copy = shared.copy_in(first)
            second_copy = shared.copy_in(second)

            self.assertEqual(first_copy.name, "report.txt")
            self.assertEqual(second_copy.name, "report (1).txt")
            self.assertEqual(first_copy.read_text(encoding="utf-8"), "first")
            self.assertEqual(second_copy.read_text(encoding="utf-8"), "second")

    def test_open_files_returns_one_result_per_input(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            sources = []
            for name in ("a.txt", "b.txt"):
                source = root / name
                source.write_text(name, encoding="utf-8")
                sources.append(source)
            runtime = FakeRuntime()
            bridge = Bridge(runtime, SharedFiles(root / "shared"))

            results = bridge.open_files("com.example.editor", sources)

            self.assertEqual(len(results), 2)
            self.assertEqual(len(runtime.calls), 2)

    def test_avd_plan_delegates_to_runtime(self):
        runtime = FakeRuntime()
        bridge = Bridge(runtime, SharedFiles(Path("/tmp/shared")))

        output = bridge.avd_plan(
            package_dir=Path("/path/to/avd"),
            qemu="/usr/bin/qemu-system-x86_64",
            data_dir=Path("/tmp/data"),
            shared_dir=Path("/tmp/shared"),
            memory_mb=4096,
            cpus=4,
        )

        self.assertEqual(output, '{"images": {"system": "/path/system.img"}}')
        self.assertEqual(
            runtime.calls,
            [
                (
                    "avd-plan",
                    "/path/to/avd",
                    "/usr/bin/qemu-system-x86_64",
                    "/tmp/data",
                    "/tmp/shared",
                    4096,
                    4,
                )
            ],
        )

    @patch("micbridge.core.subprocess.run")
    def test_mic_android_runtime_avd_plan_invokes_subprocess(self, run):
        run.return_value.stdout = '{"ok": true}'
        from micbridge.core import MicAndroidRuntime

        runtime = MicAndroidRuntime(executable="mic-androidpc-runtime")
        runtime.avd_plan(
            package_dir=Path("/path/to/avd"),
            qemu="/usr/bin/qemu-system-x86_64",
            data_dir=Path("/tmp/data"),
            shared_dir=Path("/tmp/shared"),
            memory_mb=2048,
            cpus=2,
        )

        run.assert_called_once_with(
            [
                "mic-androidpc-runtime",
                "avd-plan",
                "--package-dir",
                "/path/to/avd",
                "--qemu",
                "/usr/bin/qemu-system-x86_64",
                "--data-dir",
                "/tmp/data",
                "--shared-dir",
                "/tmp/shared",
                "--memory-mb",
                "2048",
                "--cpus",
                "2",
            ],
            capture_output=True,
            text=True,
            check=True,
        )

    def test_bridge_adb_delegates_to_runtime(self):
        runtime = FakeRuntime()
        bridge = Bridge(runtime, SharedFiles(Path("/tmp/shared")))

        packages = bridge.adb_list_packages()
        self.assertEqual(packages, "package:com.example.editor\npackage:com.example.viewer")

        bridge.adb_start_activity("com.example.editor", ".MainActivity")
        bridge.adb_install(Path("/tmp/app.apk"))
        bridge.adb_uninstall("com.example.editor")

        self.assertEqual(
            runtime.calls[-4:],
            [
                ("adb-list-packages",),
                ("adb-start-activity", "com.example.editor", ".MainActivity"),
                ("adb-install", "/tmp/app.apk"),
                ("adb-uninstall", "com.example.editor"),
            ],
        )


if __name__ == "__main__":
    unittest.main()
