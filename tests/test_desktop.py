import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from micbridge.desktop import DesktopApp, DesktopRegistry


class DesktopRegistryTests(unittest.TestCase):
    def test_render_contains_safe_exec_and_mime_types(self):
        app = DesktopApp(
            package="com.example.editor",
            mime_types=("text/plain", "text/markdown"),
            name="我的编辑器",
            shared_dir=Path("/home/user/My Files"),
        )

        rendered = app.render()

        self.assertIn('Name=我的编辑器', rendered)
        self.assertIn('Exec=mic-androidpc-bridge --shared-dir "/home/user/My Files" open com.example.editor %f', rendered)
        self.assertIn("MimeType=text/plain;text/markdown;", rendered)

    def test_install_and_uninstall(self):
        with TemporaryDirectory() as directory:
            registry = DesktopRegistry(Path(directory))
            app = DesktopApp("com.example.viewer", ("image/png",))

            path = registry.install(app)
            self.assertTrue(path.is_file())
            self.assertIn("Type=Application", path.read_text(encoding="utf-8"))
            self.assertTrue(registry.uninstall(app))
            self.assertFalse(path.exists())
            self.assertFalse(registry.uninstall(app))

    def test_invalid_package_and_mime_are_rejected(self):
        with self.assertRaises(ValueError):
            DesktopApp("bad package", ("text/plain",))
        with self.assertRaises(ValueError):
            DesktopApp("com.example.app", ("not-a-mime",))


if __name__ == "__main__":
    unittest.main()
