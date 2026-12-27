from __future__ import annotations

import contextlib
import importlib.util
import io
import os
import stat
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "syntrakey-host-preflight.py"
SPEC = importlib.util.spec_from_file_location("syntrakey_host_preflight", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
PREFLIGHT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PREFLIGHT)


class HostPreflightFilesystemTests(unittest.TestCase):
    def setUp(self) -> None:
        PREFLIGHT.failures = 0
        PREFLIGHT.warnings = 0
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)

    def tearDown(self) -> None:
        self.temp.cleanup()

    def output(self, callback) -> str:
        stream = io.StringIO()
        with contextlib.redirect_stdout(stream):
            callback()
        return stream.getvalue()

    def test_accepts_private_regular_file_owned_by_current_user(self) -> None:
        path = self.root / "service"
        path.write_text("fixture", encoding="utf-8")
        path.chmod(0o700)
        result = self.output(
            lambda: self.assertTrue(
                PREFLIGHT.check_regular_file(
                    path, uid=os.getuid(), label="fixture", executable=True
                )
            )
        )
        self.assertIn("PASS:", result)
        self.assertEqual(PREFLIGHT.failures, 0)

    def test_rejects_symlinked_regular_file(self) -> None:
        target = self.root / "target"
        target.write_text("fixture", encoding="utf-8")
        link = self.root / "link"
        link.symlink_to(target)
        result = self.output(
            lambda: self.assertFalse(
                PREFLIGHT.check_regular_file(link, uid=os.getuid(), label="fixture")
            )
        )
        self.assertIn("symbolic link", result)
        self.assertEqual(PREFLIGHT.failures, 1)

    def test_rejects_hard_linked_regular_file(self) -> None:
        target = self.root / "target"
        target.write_text("fixture", encoding="utf-8")
        alias = self.root / "alias"
        os.link(target, alias)
        result = self.output(
            lambda: self.assertFalse(
                PREFLIGHT.check_regular_file(target, uid=os.getuid(), label="fixture")
            )
        )
        self.assertIn("link count", result)
        self.assertEqual(PREFLIGHT.failures, 1)

    def test_accepts_directory_with_exact_owner_and_mode(self) -> None:
        path = self.root / "private"
        path.mkdir(mode=0o700)
        path.chmod(0o700)
        result = self.output(
            lambda: PREFLIGHT.check_directory(
                path, uid=os.getuid(), mode=0o700, label="fixture"
            )
        )
        self.assertIn("PASS:", result)
        self.assertEqual(PREFLIGHT.failures, 0)

    def test_rejects_symlinked_directory(self) -> None:
        target = self.root / "target"
        target.mkdir()
        link = self.root / "link"
        link.symlink_to(target, target_is_directory=True)
        result = self.output(
            lambda: PREFLIGHT.check_directory(
                link, uid=os.getuid(), mode=0o700, label="fixture"
            )
        )
        self.assertIn("symbolic link", result)
        self.assertEqual(PREFLIGHT.failures, 1)

    def test_rejects_wrong_directory_mode(self) -> None:
        path = self.root / "private"
        path.mkdir(mode=0o755)
        path.chmod(0o755)
        result = self.output(
            lambda: PREFLIGHT.check_directory(
                path, uid=os.getuid(), mode=0o700, label="fixture"
            )
        )
        self.assertIn("unexpected permissions", result)
        self.assertEqual(PREFLIGHT.failures, 1)

    def test_dangling_symlink_is_reported_as_unsafe_file(self) -> None:
        link = self.root / "unit"
        link.symlink_to(self.root / "missing-target")
        result = self.output(
            lambda: self.assertFalse(
                PREFLIGHT.check_regular_file(link, uid=os.getuid(), label="unit")
            )
        )
        self.assertIn("missing", result)
        self.assertEqual(PREFLIGHT.failures, 1)


if __name__ == "__main__":
    unittest.main()
