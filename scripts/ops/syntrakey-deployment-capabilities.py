#!/usr/bin/env python3
"""Read-only SyntraKey Linux deployment capability report.

Emits JSON only. Probes host metadata and selected version commands; never
creates, changes, repairs, starts, stops, reloads, or enables host resources.
"""
from __future__ import annotations

import argparse
import grp
import json
import os
import pwd
import shlex
import shutil
import stat
import subprocess
from pathlib import Path
from typing import Callable

SERVICE_USER = "syntra-guardian-auth"
IPC_GROUP = "syntra-guardian-ipc"
PATHS = {
    "trusted_config": ("/etc/syntra-guardian/rp-service.toml", "file", 0, None),
    "persistent_state": ("/var/lib/syntra-guardian-auth", "directory", None, 0o700),
    "runtime_directory": ("/run/syntra-guardian-auth", "directory", None, 0o2750),
    "service_executable": ("/usr/libexec/syntra-guardian/syntrakey-rp-service", "executable", 0, None),
}


def item(status: str, detail: str, **evidence: object) -> dict[str, object]:
    return {"status": status, "detail": detail, **evidence}


def probe_os_release(path: Path) -> dict[str, object]:
    try:
        values: dict[str, str] = {}
        for line in path.read_text(encoding="utf-8").splitlines():
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, raw = line.split("=", 1)
            parsed = shlex.split(raw, posix=True)
            if parsed:
                values[key] = parsed[0]
        if not values.get("ID"):
            return item("unknown", "OS release metadata is incomplete")
        return item("detected", "OS release metadata read successfully",
                    id=values.get("ID"), version_id=values.get("VERSION_ID"),
                    pretty_name=values.get("PRETTY_NAME"))
    except (OSError, UnicodeError, ValueError):
        return item("unknown", "OS release metadata is unavailable or malformed")


INITIAL_TARGET_DISTRIBUTIONS = {
    "debian", "ubuntu", "linuxmint", "fedora",
    "opensuse-leap", "opensuse-tumbleweed", "arch",
}


def probe_distribution_scope(os_release: dict[str, object]) -> dict[str, object]:
    if os_release.get("status") != "detected":
        return item("unknown", "distribution scope cannot be classified without OS release metadata")
    distro_id = str(os_release.get("id", "")).lower()
    version_id = str(os_release.get("version_id") or "")
    if distro_id not in INITIAL_TARGET_DISTRIBUTIONS:
        return item(
            "unsupported",
            "distribution is outside the initial compatibility target matrix; no compatibility claim is made",
            distribution_id=distro_id,
        )
    if distro_id == "debian" and version_id != "13":
        return item(
            "unsupported",
            "only Debian 13 is in the initial compatibility target matrix; no compatibility claim is made",
            distribution_id=distro_id,
            version_id=version_id,
        )
    return item(
        "detected",
        "distribution is named in the initial compatibility target matrix; this is not a tested-support claim",
        distribution_id=distro_id,
        version_id=version_id,
    )


def is_trusted_executable(executable: str) -> bool:
    path = Path(executable)
    if not path.is_absolute():
        return False
    try:
        info = path.lstat()
        if (
            not stat.S_ISREG(info.st_mode)
            or info.st_uid != 0
            or info.st_nlink != 1
            or not info.st_mode & 0o111
            or info.st_mode & (0o022 | stat.S_ISUID | stat.S_ISGID)
        ):
            return False
        parent = path.parent
        while True:
            parent_info = parent.lstat()
            if (
                not stat.S_ISDIR(parent_info.st_mode)
                or parent_info.st_uid != 0
                or parent_info.st_mode & 0o022
            ):
                return False
            if parent == parent.parent:
                break
            parent = parent.parent
    except OSError:
        return False
    return True


def probe_version_command(
    name: str,
    *,
    lookup: Callable[[str], str | None] = shutil.which,
    runner: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run,
    executable_check: Callable[[str], bool] = is_trusted_executable,
) -> dict[str, object]:
    executable = lookup(name)
    if executable is None:
        return item("unsupported", f"{name} is not installed")
    if not executable_check(executable):
        return item("unsupported", f"{name} executable is not a trusted root-owned system binary")
    try:
        result = runner([executable, "--version"], stdin=subprocess.DEVNULL,
                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                        text=True, timeout=3, check=False)
    except (OSError, subprocess.SubprocessError):
        return item("unknown", f"{name} version could not be queried")
    if result.returncode != 0:
        return item("unknown", f"{name} version query failed")
    lines = result.stdout.splitlines()
    if not lines or not lines[0]:
        return item("unknown", f"{name} returned no version information")
    return item("verified", f"{name} version query succeeded", version=lines[0][:160])


def probe_service_manager(
    root: Path,
    *,
    lookup: Callable[[str], str | None] = shutil.which,
    runner: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run,
    executable_check: Callable[[str], bool] = is_trusted_executable,
) -> dict[str, object]:
    systemd_runtime = root / "run/systemd/system"
    systemctl = probe_version_command(
        "systemctl", lookup=lookup, runner=runner, executable_check=executable_check
    )
    runtime_parent = root
    for component in Path("run/systemd").parts:
        runtime_parent = runtime_parent / component
        try:
            parent_info = runtime_parent.lstat()
        except FileNotFoundError:
            break
        except OSError:
            return item("unknown", "systemd runtime parent path could not be inspected")
        if stat.S_ISLNK(parent_info.st_mode):
            return item("unknown", "systemd runtime parent path contains a symbolic link")
        if not stat.S_ISDIR(parent_info.st_mode):
            return item("unknown", "systemd runtime parent path is not a directory")
    try:
        runtime_info = systemd_runtime.lstat()
    except FileNotFoundError:
        runtime_info = None
    except OSError:
        return item("unknown", "systemd runtime marker could not be inspected")
    if runtime_info is not None and stat.S_ISLNK(runtime_info.st_mode):
        return item("unknown", "systemd runtime marker is a symbolic link; active manager cannot be verified")
    if runtime_info is not None and stat.S_ISDIR(runtime_info.st_mode):
        if systemctl["status"] == "verified":
            return item("verified", "systemd runtime and systemctl version are present",
                        manager="systemd", version=systemctl.get("version"))
        return item("detected", "systemd runtime is present; systemctl could not be verified",
                    manager="systemd")
    for name in ("rc-status", "runit", "s6-svscan"):
        if lookup(name):
            return item("unsupported", f"{name} indicates a non-reference service manager",
                        manager=name)
    if systemctl["status"] == "verified":
        return item("detected", "systemctl is installed but systemd runtime is not active",
                    manager="systemd")
    return item("unknown", "no active service manager could be identified")


def probe_identities(
    user_lookup: Callable[[str], object] = pwd.getpwnam,
    group_lookup: Callable[[str], object] = grp.getgrnam,
) -> dict[str, object]:
    try:
        service = user_lookup(SERVICE_USER)
    except KeyError:
        return item("unsupported", "required dedicated service account is absent")
    try:
        group = group_lookup(IPC_GROUP)
    except KeyError:
        return item("unsupported", "required dedicated IPC group is absent")
    if service.pw_uid == 0 or service.pw_gid != group.gr_gid:
        return item("unsupported", "service account is root or does not use the dedicated IPC group")
    return item("verified", "dedicated non-root service account and IPC group are present")


def probe_path(
    root: Path, spec: tuple[str, str, int | None, int | None], service_uid: int | None
) -> dict[str, object]:
    relative, kind, fixed_uid, expected_mode = spec
    path = root / relative.lstrip("/")
    parent = root
    for component in Path(relative.lstrip("/")).parts[:-1]:
        parent = parent / component
        try:
            parent_info = parent.lstat()
        except FileNotFoundError:
            break
        except OSError:
            return item("unknown", "a parent path component could not be inspected")
        if stat.S_ISLNK(parent_info.st_mode):
            return item("unsupported", "symbolic links in parent path components are not accepted")
        if not stat.S_ISDIR(parent_info.st_mode):
            return item("unsupported", "a parent path component is not a directory")
    try:
        info = path.lstat()
    except FileNotFoundError:
        return item("unsupported", f"required {kind} is absent")
    except OSError:
        return item("unknown", f"required {kind} could not be inspected")
    if stat.S_ISLNK(info.st_mode):
        return item("unsupported", "symbolic links are not accepted for this resource")
    valid_type = stat.S_ISDIR(info.st_mode) if kind == "directory" else stat.S_ISREG(info.st_mode)
    if not valid_type:
        return item("unsupported", f"resource is not a regular {kind}")
    expected_uid = fixed_uid if fixed_uid is not None else service_uid
    if expected_uid is None:
        return item("unknown", "service account is unavailable; owner cannot be verified")
    if info.st_uid != expected_uid:
        return item("unsupported", "resource owner does not match the reference deployment")
    if expected_mode is not None and stat.S_IMODE(info.st_mode) != expected_mode:
        return item("unsupported", "resource permissions do not match the reference deployment")
    if kind == "executable" and not info.st_mode & 0o111:
        return item("unsupported", "service executable has no execute permission")
    if kind in ("file", "executable") and (
        info.st_nlink != 1
        or info.st_mode & 0o022
        or info.st_mode & (stat.S_ISUID | stat.S_ISGID)
    ):
        return item("unsupported", "root-owned file link count or permissions are unsafe")
    return item("verified", f"resource type, owner, and applicable permissions match: {relative}")


def probe_mac(root: Path) -> dict[str, object]:
    result: dict[str, object] = {}
    apparmor = root / "sys/module/apparmor/parameters/enabled"
    try:
        enabled = apparmor.read_text(encoding="ascii").strip().upper()
        if enabled != "Y":
            result["apparmor"] = item("unsupported", "AppArmor kernel interface reports disabled")
        else:
            profiles = root / "sys/kernel/security/apparmor/profiles"
            try:
                lines = profiles.read_text(encoding="utf-8").splitlines()
            except OSError:
                result["apparmor"] = item(
                    "detected", "AppArmor kernel support is enabled; active profile enforcement is unknown"
                )
            else:
                enforcing = [line for line in lines if line.rstrip().endswith("(enforce)")]
                if enforcing:
                    result["apparmor"] = item(
                        "verified", "AppArmor reports one or more enforcing profiles",
                        enforcing_profile_count=len(enforcing)
                    )
                elif lines:
                    result["apparmor"] = item(
                        "unsupported", "AppArmor profiles are present but none report enforce mode"
                    )
                else:
                    result["apparmor"] = item(
                        "unsupported", "AppArmor is enabled but no loaded profiles were reported"
                    )
    except OSError:
        result["apparmor"] = item("unknown", "AppArmor availability or enforcement state is unknown")
    selinux = root / "sys/fs/selinux/enforce"
    try:
        enforcing = selinux.read_text(encoding="ascii").strip()
        result["selinux"] = (
            item("verified", "SELinux reports enforcing mode")
            if enforcing == "1" else item("unsupported", "SELinux is present but not enforcing")
        )
    except OSError:
        result["selinux"] = item("unknown", "SELinux availability or enforcement state is unknown")
    return result


def build_report(
    root: Path = Path("/"),
    *,
    lookup: Callable[[str], str | None] = shutil.which,
    runner: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run,
    executable_check: Callable[[str], bool] = is_trusted_executable,
    user_lookup: Callable[[str], object] = pwd.getpwnam,
    group_lookup: Callable[[str], object] = grp.getgrnam,
) -> dict[str, object]:
    identity = probe_identities(user_lookup, group_lookup)
    service_uid = None
    if identity["status"] == "verified":
        try:
            service_uid = user_lookup(SERVICE_USER).pw_uid
        except KeyError:
            identity = item("unknown", "service account changed during report collection")
    os_release = probe_os_release(root / "etc/os-release")
    return {
        "schema_version": 1,
        "read_only": True,
        "host": {
            "os_release": os_release,
            "distribution_scope": probe_distribution_scope(os_release),
            "python": item("detected", "Python runtime executing the report",
                           version=os.sys.version.split()[0]),
        },
        "service_manager": probe_service_manager(
            root, lookup=lookup, runner=runner, executable_check=executable_check
        ),
        "systemd_analyze": probe_version_command(
            "systemd-analyze", lookup=lookup, runner=runner, executable_check=executable_check
        ),
        "systemd_security_features": item(
            "unknown",
            "directive-level support and effective sandboxing require native unit acceptance; version alone is insufficient"
        ),
        "identities": identity,
        "paths": {
            name: probe_path(root, spec, service_uid)
            for name, spec in PATHS.items()
        },
        "mandatory_access_control": probe_mac(root),
        "authorization_enabled": False,
        "notes": [
            "Presence or version detection does not prove that a service is safe to start.",
            "Unknown means the capability could not be established; it is not a pass.",
            "No host resources were created, changed, repaired, or started.",
        ],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("/"),
                        help="alternate filesystem root for tests; does not chroot")
    args = parser.parse_args()
    print(json.dumps(build_report(args.root), sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
