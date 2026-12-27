from __future__ import annotations

import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock

SCRIPT = Path(__file__).resolve().parents[1] / "syntrakey-deployment-capabilities.py"
SPEC = importlib.util.spec_from_file_location("syntrakey_deployment_capabilities", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CAPABILITIES = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CAPABILITIES)


class DeploymentCapabilityTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)

    def tearDown(self) -> None:
        self.temp.cleanup()

    def test_os_release_is_reported_without_executing_shell_content(self) -> None:
        path = self.root / "os-release"
        path.write_text('ID=debian\nVERSION_ID="13"\nPRETTY_NAME="Debian GNU/Linux 13"\n')
        result = CAPABILITIES.probe_os_release(path)
        self.assertEqual(result["status"], "detected")
        self.assertEqual(result["id"], "debian")
        self.assertEqual(result["version_id"], "13")

    def test_malformed_or_missing_os_release_is_unknown(self) -> None:
        self.assertEqual(CAPABILITIES.probe_os_release(self.root / "missing")["status"], "unknown")
        path = self.root / "bad"
        path.write_text('ID="unterminated\n')
        self.assertEqual(CAPABILITIES.probe_os_release(path)["status"], "unknown")

    def test_distribution_scope_distinguishes_target_and_unknown_distros(self) -> None:
        debian = CAPABILITIES.probe_distribution_scope({
            "status": "detected", "id": "debian", "version_id": "13"
        })
        self.assertEqual(debian["status"], "detected")
        self.assertIn("not a tested-support claim", debian["detail"])
        unknown = CAPABILITIES.probe_distribution_scope({
            "status": "detected", "id": "example-linux", "version_id": "1"
        })
        self.assertEqual(unknown["status"], "unsupported")
        self.assertIn("no compatibility claim", unknown["detail"])
        old_debian = CAPABILITIES.probe_distribution_scope({
            "status": "detected", "id": "debian", "version_id": "12"
        })
        self.assertEqual(old_debian["status"], "unsupported")

    def test_service_account_disappearing_during_report_is_unknown_not_crash(self) -> None:
        service = SimpleNamespace(pw_uid=1001, pw_gid=1002)
        group = SimpleNamespace(gr_gid=1002)
        calls = 0

        def changing_user_lookup(_: str) -> object:
            nonlocal calls
            calls += 1
            if calls == 1:
                return service
            raise KeyError

        report = CAPABILITIES.build_report(
            self.root,
            lookup=lambda _: None,
            user_lookup=changing_user_lookup,
            group_lookup=lambda _: group,
        )
        self.assertEqual(report["identities"]["status"], "unknown")
        self.assertIn("changed during report collection", report["identities"]["detail"])
        self.assertFalse(report["authorization_enabled"])

    def test_version_command_missing_is_unsupported(self) -> None:
        result = CAPABILITIES.probe_version_command("systemctl", lookup=lambda _: None)
        self.assertEqual(result["status"], "unsupported")

    def test_untrusted_version_executable_is_not_run(self) -> None:
        runner = Mock()
        result = CAPABILITIES.probe_version_command(
            "systemctl", lookup=lambda _: "/tmp/systemctl", runner=runner,
            executable_check=lambda _: False,
        )
        self.assertEqual(result["status"], "unsupported")
        runner.assert_not_called()

    def test_version_command_failure_is_unknown(self) -> None:
        runner = Mock(return_value=subprocess.CompletedProcess([], 1, "", ""))
        result = CAPABILITIES.probe_version_command(
            "systemctl", lookup=lambda _: "/usr/bin/systemctl", runner=runner,
            executable_check=lambda _: True,
        )
        self.assertEqual(result["status"], "unknown")
        self.assertEqual(runner.call_args.args[0], ["/usr/bin/systemctl", "--version"])
        self.assertEqual(runner.call_args.kwargs["timeout"], 3)

    def test_inactive_systemctl_is_detected_not_verified_as_active(self) -> None:
        runner = Mock(return_value=subprocess.CompletedProcess([], 0, "systemd 257\n", ""))
        result = CAPABILITIES.probe_service_manager(
            self.root, lookup=lambda name: "/usr/bin/systemctl" if name == "systemctl" else None,
            runner=runner, executable_check=lambda _: True,
        )
        self.assertEqual(result["status"], "detected")
        self.assertIn("not active", result["detail"])

    def test_active_systemd_requires_runtime_marker_and_version(self) -> None:
        (self.root / "run/systemd/system").mkdir(parents=True)
        runner = Mock(return_value=subprocess.CompletedProcess([], 0, "systemd 257\n", ""))
        result = CAPABILITIES.probe_service_manager(
            self.root, lookup=lambda name: "/usr/bin/systemctl" if name == "systemctl" else None,
            runner=runner, executable_check=lambda _: True,
        )
        self.assertEqual(result["status"], "verified")
        self.assertEqual(result["manager"], "systemd")

    def test_symlinked_systemd_runtime_marker_is_not_verified(self) -> None:
        target = self.root / "real-systemd"
        target.mkdir()
        runtime_parent = self.root / "run/systemd"
        runtime_parent.mkdir(parents=True)
        (runtime_parent / "system").symlink_to(target, target_is_directory=True)
        runner = Mock(return_value=subprocess.CompletedProcess([], 0, "systemd 257\\n", ""))
        result = CAPABILITIES.probe_service_manager(
            self.root, lookup=lambda name: "/usr/bin/systemctl" if name == "systemctl" else None,
            runner=runner, executable_check=lambda _: True,
        )
        self.assertEqual(result["status"], "unknown")
        self.assertIn("symbolic link", result["detail"])

    def test_symlinked_systemd_runtime_parent_is_not_verified(self) -> None:
        target = self.root / "real-run"
        (target / "systemd/system").mkdir(parents=True)
        (self.root / "run").symlink_to(target, target_is_directory=True)
        runner = Mock(return_value=subprocess.CompletedProcess([], 0, "systemd 257\\n", ""))
        result = CAPABILITIES.probe_service_manager(
            self.root, lookup=lambda name: "/usr/bin/systemctl" if name == "systemctl" else None,
            runner=runner,
        )
        self.assertEqual(result["status"], "unknown")
        self.assertIn("parent path", result["detail"])

    def test_non_reference_service_manager_is_unsupported(self) -> None:
        result = CAPABILITIES.probe_service_manager(
            self.root, lookup=lambda name: "/usr/bin/rc-status" if name == "rc-status" else None
        )
        self.assertEqual(result["status"], "unsupported")

    def test_missing_identities_are_unsupported(self) -> None:
        def missing(_: str) -> object:
            raise KeyError
        result = CAPABILITIES.probe_identities(missing, missing)
        self.assertEqual(result["status"], "unsupported")

    def test_identity_collision_or_wrong_group_is_unsupported(self) -> None:
        user = lambda _: SimpleNamespace(pw_uid=0, pw_gid=42)
        group = lambda _: SimpleNamespace(gr_gid=42)
        self.assertEqual(CAPABILITIES.probe_identities(user, group)["status"], "unsupported")

    def test_missing_and_wrong_mode_paths_are_unsupported(self) -> None:
        spec = ("/state", "directory", None, 0o700)
        self.assertEqual(CAPABILITIES.probe_path(self.root, spec, 1000)["status"], "unsupported")
        path = self.root / "state"
        path.mkdir(mode=0o755)
        path.chmod(0o755)
        self.assertEqual(CAPABILITIES.probe_path(self.root, spec, 1000)["status"], "unsupported")

    def test_privileged_executable_mode_bits_are_unsupported(self) -> None:
        executable = self.root / "service"
        executable.write_text("#!/bin/sh\\n")
        executable.chmod(0o4755)
        result = CAPABILITIES.probe_path(
            self.root, ("/service", "executable", executable.stat().st_uid, None), None
        )
        self.assertEqual(result["status"], "unsupported")
        self.assertIn("permissions are unsafe", result["detail"])

    def test_symlinked_parent_path_component_is_unsupported(self) -> None:
        real = self.root / "real-var-lib"
        real.mkdir()
        (self.root / "var").mkdir()
        (self.root / "var/lib").symlink_to(real, target_is_directory=True)
        (real / "state").mkdir(mode=0o700)
        result = CAPABILITIES.probe_path(
            self.root, ("/var/lib/state", "directory", None, 0o700), 1000
        )
        self.assertEqual(result["status"], "unsupported")
        self.assertIn("parent path", result["detail"])

    def test_symlinked_resource_is_unsupported(self) -> None:
        target = self.root / "target"
        target.mkdir()
        (self.root / "state").symlink_to(target, target_is_directory=True)
        result = CAPABILITIES.probe_path(
            self.root, ("/state", "directory", None, 0o700), 1000
        )
        self.assertEqual(result["status"], "unsupported")

    def test_mac_unknown_is_not_reported_as_verified(self) -> None:
        result = CAPABILITIES.probe_mac(self.root)
        self.assertEqual(result["apparmor"]["status"], "unknown")
        self.assertEqual(result["selinux"]["status"], "unknown")

    def test_apparmor_kernel_enabled_without_profile_list_is_only_detected(self) -> None:
        enabled = self.root / "sys/module/apparmor/parameters/enabled"
        enabled.parent.mkdir(parents=True)
        enabled.write_text("Y\n")
        self.assertEqual(CAPABILITIES.probe_mac(self.root)["apparmor"]["status"], "detected")

    def test_mac_profile_and_selinux_enforcement_states_are_distinguished(self) -> None:
        enabled = self.root / "sys/module/apparmor/parameters/enabled"
        enabled.parent.mkdir(parents=True)
        enabled.write_text("Y\n")
        profiles = self.root / "sys/kernel/security/apparmor/profiles"
        profiles.parent.mkdir(parents=True)
        profiles.write_text("syntra-guardian (enforce)\nother (complain)\n")
        selinux = self.root / "sys/fs/selinux/enforce"
        selinux.parent.mkdir(parents=True)
        selinux.write_text("0\n")
        result = CAPABILITIES.probe_mac(self.root)
        self.assertEqual(result["apparmor"]["status"], "verified")
        self.assertEqual(result["apparmor"]["enforcing_profile_count"], 1)
        self.assertEqual(result["selinux"]["status"], "unsupported")

    def test_report_declares_read_only_and_non_authorizing(self) -> None:
        report = CAPABILITIES.build_report(
            self.root, lookup=lambda _: None,
            user_lookup=lambda _: (_ for _ in ()).throw(KeyError),
            group_lookup=lambda _: (_ for _ in ()).throw(KeyError),
        )
        self.assertTrue(report["read_only"])
        self.assertFalse(report["authorization_enabled"])
        self.assertEqual(report["schema_version"], 1)
        self.assertEqual(report["host"]["os_release"]["status"], "unknown")
        self.assertEqual(report["systemd_security_features"]["status"], "unknown")


if __name__ == "__main__":
    unittest.main()
