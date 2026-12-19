import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from micbridge.settings import SettingsStore


class SettingsTests(unittest.TestCase):
    def test_gapps_defaults_off_and_persists_toggle(self):
        with TemporaryDirectory() as directory:
            store = SettingsStore(Path(directory) / "settings.json")
            self.assertFalse(store.load().gapps_enabled)
            store.set_gapps(True)
            self.assertTrue(store.load().gapps_enabled)
            store.set_gapps(False)
            self.assertFalse(store.load().gapps_enabled)

    def test_invalid_json_falls_back_to_safe_defaults(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "settings.json"
            path.write_text("not json", encoding="utf-8")
            self.assertFalse(SettingsStore(path).load().gapps_enabled)


if __name__ == "__main__":
    unittest.main()
