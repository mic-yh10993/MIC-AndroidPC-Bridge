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


if __name__ == "__main__":
    unittest.main()
