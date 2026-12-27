# SPDX-License-Identifier: GPL-3.0-only
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import candidate


class CandidateTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.build = self.root / "build"
        self.build.mkdir()
        self.out = self.root / "candidate"
        for name in candidate.IMAGES:
            (self.build / name).write_bytes(name.encode())

    def stage(self, source="a" * 40):
        with contextlib.redirect_stdout(io.StringIO()):
            candidate.stage(self.build, self.out, "b" * 40, source, "123", "1")

    def verify(self):
        with contextlib.redirect_stdout(io.StringIO()):
            return candidate.verify(self.out)

    def test_valid(self):
        self.stage()
        self.assertEqual(self.verify()["source_sha"], "a" * 40)

    def test_telemetry(self):
        with contextlib.redirect_stdout(io.StringIO()):
            candidate.stage(self.build, self.out, "b" * 40, "a" * 40, "123", "1", "ciy1-telemetry")
        meta = self.verify()
        self.assertEqual(meta["target"], "ciy1-telemetry")
        self.assertEqual(meta["purpose"], "telemetry-receiver-only; no upload")
        meta["purpose"] = "verification-only; no upload"
        with self.assertRaises(ValueError):
            candidate.check_metadata(meta)

    def test_main(self):
        with contextlib.redirect_stdout(io.StringIO()):
            candidate.stage(self.build, self.out, "b" * 40, "a" * 40, "123", "1", "ciy1-main")
        meta = self.verify()
        self.assertEqual(meta["target"], "ciy1-main")
        self.assertEqual(meta["purpose"], "lcd-main-build-only; no upload")

    def test_corrupt(self):
        self.stage()
        (self.out / "firmware.bin").write_bytes(b"changed")
        with self.assertRaises(ValueError):
            self.verify()

    def test_missing(self):
        (self.build / "partitions.bin").unlink()
        with self.assertRaises(ValueError):
            self.stage()
        self.assertFalse(self.out.exists())

    def test_empty(self):
        (self.build / "firmware.bin").write_bytes(b"")
        with self.assertRaises(ValueError):
            self.stage()

    def test_wrong_sha(self):
        with self.assertRaises(ValueError):
            self.stage("not-a-sha")

    def test_unexpected_file(self):
        self.stage()
        (self.out / "extra.bin").write_bytes(b"extra")
        with self.assertRaises(ValueError):
            self.verify()

    def test_no_overwrite(self):
        self.stage()
        with self.assertRaises(FileExistsError):
            self.stage()

    def test_metadata_mutation(self):
        self.stage()
        p = self.out / candidate.METADATA
        p.write_text(p.read_text().replace("123", "456"))
        with self.assertRaises(ValueError):
            self.verify()


if __name__ == "__main__":
    unittest.main(verbosity=2)
