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


class HostPreflightConfigIdentityTests(unittest.TestCase):
    def test_accepts_exact_schema_and_distinct_positive_uids(self) -> None:
        valid, reason = PREFLIGHT.validate_config_identity(
            {"version": 1, "agent_uid": 1001, "approval_uid": 1002}, 1000
        )
        self.assertTrue(valid, reason)

    def test_rejects_missing_or_extra_configuration_fields(self) -> None:
        cases = (
            {"version": 1, "agent_uid": 1001},
            {"version": 1, "agent_uid": 1001, "approval_uid": 1002, "extra": 1},
        )
        for data in cases:
            with self.subTest(data=data):
                valid, _ = PREFLIGHT.validate_config_identity(data, 1000)
                self.assertFalse(valid)

    def test_rejects_boolean_values_even_though_bool_is_an_int_subclass(self) -> None:
        data = {"version": True, "agent_uid": 1001, "approval_uid": 1002}
        valid, reason = PREFLIGHT.validate_config_identity(data, 1000)
        self.assertFalse(valid)
        self.assertIn("integers", reason)

    def test_rejects_unsupported_version(self) -> None:
        valid, reason = PREFLIGHT.validate_config_identity(
            {"version": 2, "agent_uid": 1001, "approval_uid": 1002}, 1000
        )
        self.assertFalse(valid)
        self.assertIn("version", reason)

    def test_rejects_zero_and_negative_client_uids(self) -> None:
        for agent_uid, approval_uid in ((0, 1002), (-1, 1002), (1001, 0), (1001, -2)):
            with self.subTest(agent_uid=agent_uid, approval_uid=approval_uid):
                valid, _ = PREFLIGHT.validate_config_identity(
                    {"version": 1, "agent_uid": agent_uid, "approval_uid": approval_uid},
                    1000,
                )
                self.assertFalse(valid)

    def test_rejects_uid_collisions_with_service_or_other_client(self) -> None:
        cases = ((1000, 1002, 1000), (1001, 1000, 1000), (1001, 1001, 1000))
        for agent_uid, approval_uid, service_uid in cases:
            with self.subTest(
                agent_uid=agent_uid, approval_uid=approval_uid, service_uid=service_uid
            ):
                valid, _ = PREFLIGHT.validate_config_identity(
                    {"version": 1, "agent_uid": agent_uid, "approval_uid": approval_uid},
                    service_uid,
                )
                self.assertFalse(valid)

    def test_accepts_client_with_ipc_supplementary_group(self) -> None:
        account = type("Passwd", (), {"pw_uid": 1001, "pw_name": "syntra-agent", "pw_gid": 100})()
        valid, reason = PREFLIGHT.validate_client_principal(
            1001, 1000, 200,
            user_lookup=lambda uid: account,
            groups_for_user=lambda name, gid: [gid, 200],
        )
        self.assertTrue(valid, reason)

    def test_accepts_client_with_ipc_as_primary_group(self) -> None:
        account = type("Passwd", (), {"pw_uid": 1001, "pw_name": "syntra-approval", "pw_gid": 200})()
        valid, reason = PREFLIGHT.validate_client_principal(
            1001, 1000, 200,
            user_lookup=lambda uid: account,
            groups_for_user=lambda name, gid: [gid],
        )
        self.assertTrue(valid, reason)

    def test_rejects_absent_client_account(self) -> None:
        valid, reason = PREFLIGHT.validate_client_principal(
            1001, 1000, 200,
            user_lookup=lambda uid: (_ for _ in ()).throw(KeyError(uid)),
            groups_for_user=lambda name, gid: [gid, 200],
        )
        self.assertFalse(valid)
        self.assertIn("does not resolve", reason)

    def test_rejects_uid_that_resolves_to_a_different_account_record(self) -> None:
        account = type("Passwd", (), {"pw_uid": 1002, "pw_name": "wrong-user", "pw_gid": 100})()
        valid, reason = PREFLIGHT.validate_client_principal(
            1001, 1000, 200,
            user_lookup=lambda uid: account,
            groups_for_user=lambda name, gid: [gid, 200],
        )
        self.assertFalse(valid)
        self.assertIn("unexpected account", reason)

    def test_rejects_client_without_ipc_group_membership(self) -> None:
        account = type("Passwd", (), {"pw_uid": 1001, "pw_name": "syntra-agent", "pw_gid": 100})()
        valid, reason = PREFLIGHT.validate_client_principal(
            1001, 1000, 200,
            user_lookup=lambda uid: account,
            groups_for_user=lambda name, gid: [100, 201],
        )
        self.assertFalse(valid)
        self.assertIn("not a member", reason)

    def test_fails_closed_when_nss_group_lookup_fails(self) -> None:
        account = type("Passwd", (), {"pw_uid": 1001, "pw_name": "syntra-agent", "pw_gid": 100})()
        valid, reason = PREFLIGHT.validate_client_principal(
            1001, 1000, 200,
            user_lookup=lambda uid: account,
            groups_for_user=lambda name, gid: (_ for _ in ()).throw(OSError("NSS unavailable")),
        )
        self.assertFalse(valid)
        self.assertIn("could not be established", reason)

    def test_rejects_root_service_collision_and_root_ipc_group(self) -> None:
        for uid, service_uid, ipc_gid in ((0, 1000, 200), (1000, 1000, 200), (1001, 1000, 0)):
            with self.subTest(uid=uid, service_uid=service_uid, ipc_gid=ipc_gid):
                valid, _ = PREFLIGHT.validate_client_principal(
                    uid, service_uid, ipc_gid,
                    user_lookup=lambda value: None,
                    groups_for_user=lambda name, gid: [gid, ipc_gid],
                )
                self.assertFalse(valid)

    def test_rejects_non_mapping_configuration(self) -> None:
        for data in (None, [], "version=1"):
            with self.subTest(data=data):
                valid, _ = PREFLIGHT.validate_config_identity(data, 1000)
                self.assertFalse(valid)


if __name__ == "__main__":
    unittest.main()
