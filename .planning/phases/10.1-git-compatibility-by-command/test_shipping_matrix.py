import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


PHASE = Path(__file__).resolve().parent
SHIPPING = "10.1-SHIPPING.json"


class ShippingMatrixTest(unittest.TestCase):
    def validate(self, data):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ("10.1-BASELINE.json", "10.1-DECISION.json"):
                shutil.copyfile(PHASE / name, root / name)
            path = root / SHIPPING
            path.write_text(json.dumps(data), encoding="utf-8")
            return subprocess.run(
                [
                    sys.executable,
                    str(PHASE / "matrix.py"),
                    "verify",
                    str(path),
                    "--stage",
                    "shipping",
                ],
                capture_output=True,
                text=True,
                check=False,
            )

    def setUp(self):
        self.data = json.loads((PHASE / SHIPPING).read_text(encoding="utf-8"))

    def row(self, row_id):
        return next(row for row in self.data["observations"] if row["id"] == row_id)

    def assert_rejected(self, diagnostic):
        result = self.validate(self.data)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(diagnostic, result.stdout)

    def test_recorded_matrix_passes(self):
        result = self.validate(self.data)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_failed_hook_control(self):
        self.row("git255-control/shipping/configured_hook_control")["exit"] = 1
        self.assert_rejected("invalid configured-hook control")

    def test_wrong_refusal_command(self):
        self.row("ubuntu/shipping/refuse cut")["argv"] = ["wsx", "check", "--json"]
        self.assert_rejected("wrong refusal invocation")

    def test_new_variants_are_distinct(self):
        self.row("ubuntu/shipping/refuse new --no-sync")["argv"].remove("--no-sync")
        self.assert_rejected("wrong refusal invocation")

    def test_failed_ci(self):
        self.data["checks"]["10.1-committed-ci-all"]["exit"] = 1
        self.assert_rejected("missing successful pinned CI gate")

    def test_missing_package_revision(self):
        del self.data["lanes"]["ubuntu"]["package_version"]
        self.assert_rejected("incorrect baseline package revision or image digest")


if __name__ == "__main__":
    unittest.main()
