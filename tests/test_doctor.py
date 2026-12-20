import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from micbridge.doctor import Check, DoctorReport, collect


class DoctorTests(unittest.TestCase):
    def test_report_serializes_and_required_failure_controls_status(self):
        report = DoctorReport((Check("required", False, "broken"), Check("optional", False, "missing", False)))
        payload = json.loads(report.to_json())
        self.assertFalse(report.ok)
        self.assertFalse(payload["ok"])
        self.assertEqual(len(payload["checks"]), 2)

    @patch("micbridge.doctor.shutil.which", side_effect=lambda command: "/bin/" + command if command == "mic-androidpc-runtime" else None)
    def test_collect_accepts_existing_shared_directory(self, _which):
        with TemporaryDirectory() as directory:
            report = collect(Path(directory) / "shared")
            self.assertTrue(any(check.name == "mic-androidpc-runtime" and check.ok for check in report.checks))
            self.assertTrue(any(check.name == "shared directory" and check.ok for check in report.checks))

    @patch(
        "micbridge.doctor.shutil.which",
        side_effect=lambda command: "/bin/" + command if command == "mic-androidpc-runtime" else None,
    )
    @patch.object(Path, "exists", return_value=False)
    def test_collect_reports_optional_kvm_qemu_adb_missing(self, _exists, _which):
        with TemporaryDirectory() as directory:
            report = collect(Path(directory) / "shared")
            names = {check.name for check in report.checks}
            self.assertIn("qemu-system-x86_64", names)
            self.assertIn("adb", names)
            self.assertIn("kvm device", names)
            # All optional, missing should not make report fail
            self.assertTrue(report.ok)
            new_optional = {"qemu-system-x86_64", "adb", "kvm device"}
            for name in new_optional:
                check = next(c for c in report.checks if c.name == name)
                self.assertFalse(check.ok, f"{name} should be missing in sandbox")


if __name__ == "__main__":
    unittest.main()
