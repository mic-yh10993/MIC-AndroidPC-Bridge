import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import quote
from unittest.mock import patch

from arcbridge.core import Bridge, SharedFiles


class FakeRuntime:
    def __init__(self):
        self.calls = []

    def launch(self, package: str, uri: str | None = None) -> None:
        self.calls.append((package, uri))


class BridgeTests(unittest.TestCase):
    @patch("arcbridge.core.subprocess.run")
    def test_waydroid_open_targets_package_with_p_flag(self, run):
        from arcbridge.core import WaydroidRuntime

        WaydroidRuntime().launch("com.example.editor", "file:///tmp/report.txt")

        run.assert_called_once_with(
            [
                "waydroid",
                "shell",
                "am",
                "start",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                "file:///tmp/report.txt",
                "-p",
                "com.example.editor",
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


if __name__ == "__main__":
    unittest.main()
