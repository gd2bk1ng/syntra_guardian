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
        return item(
            "detected",
            "OS release metadata read successfully",
            id=values.get("ID"),
            version_id=values.get("VERSION_ID"),
            pretty_name=values.get("PRETTY_NAME"),
        )
    except (OSError, UnicodeError, ValueError):
        return item("unknown", "OS release metadata is unavailable or malformed")


def probe_version_command(
    name: str,
    *,
    lookup: Callable[[str], str | None] = shutil.which,
    runner: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run,
) -> dict[str, object]:
    executable = lookup(name)
    if executable is None:
        return item("unsupported", f"{name} is not installed")
    try:
        result = runner(
            [executable, "--version"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=3,
            check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return item("unknown", f"{name} version could not be queried")
    if result.returncode != 0:
        return item("unknown", f"{name} version query failed")
    first_line = result.stdout.splitlines()[0] if result.stdout.splitlines() else ""
    if not first_line:
        return item("unknown", f"{name} returned no version information")
    return item("verified", f"{name} version query succeeded", version=first_line[:160])


def probe_service_manager(
    root: Path,
    *,
    lookup: Callable[[str], str | None] = shutil.which,
    runner: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run,
) -> dict[str, object]:
    systemd_runtime = root / "run/systemd/system"
    systemctl = probe_version_command("systemctl", lookup=lookup, runner=runner)
    if systemd_runtime.is_dir():
        if systemctl["status"] == "verified":
            return item("verified", "systemd runtime and systemctl version are present",
                        manager="systemd", version=systemctl.get("version"))
        return item("detected", "systemd runtime is present; systemctl could not be verified",
                    manager="systemd")
    alternatives = ("rc-status", "runit", "s6-svscan")
    for name in alternatives:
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


def probe_path(root: Path, spec: tuple[str, str, int | None, int | None], service_uid: int | None) -> dict[str, object]:
    relative, kind, fixed_uid, expected_mode = spec
    path = root / relative.lstrip("/")
    try:
        info = path.lstat()
    except FileNotFoundError:
        return item("unsupported", f"required {kind} is absent")
    except OSError:
        return item("unknown", f"required {kind} could not be inspected")
    if stat.S_ISLNK(info.st_mode):
        return item("unsupported", "symbolic links are not accepted for this resource")
    valid_type = (
        stat.S_ISDIR(info.st_mode) if kind == "directory"
        else stat.S_ISREG(info.st_mode)
    )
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
    if kind == "file" and (info.st_nlink != 1 or info.st_mode & 0o022):
        return item("unsupported", "trusted configuration link count or permissions are unsafe")
    return item("verified", f"resource type, owner, and applicable permissions match: {relative}")


def probe_mac(root: Path) -> dict[str, object]:
    result: dict[str, object] = {}
    apparmor = root / "sys/module/apparmor/parameters/enabled"
    try:
        enabled = apparmor.read_text(encoding="ascii").strip().upper()
        result["apparmor"] = (
            item("verified", "AppArmor kernel interface reports enforcing capability available")
            if enabled == "Y" else item("unsupported", "AppArmor kernel interface reports disabled")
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
    user_lookup: Callable[[str], object] = pwd.getpwnam,
    group_lookup: Callable[[str], object] = grp.getgrnam,
) -> dict[str, object]:
    identity = probe_identities(user_lookup, group_lookup)
    service_uid = None
    if identity["status"] == "verified":
        service_uid = user_lookup(SERVICE_USER).pw_uid
    paths = {
        name: probe_path(root, spec, service_uid)
        for name, spec in PATHS.items()
    }
    return {
        "schema_version": 1,
        "read_only": True,
        "host": {
            "os_release": probe_os_release(root / "etc/os-release"),
            "python": item("detected", "Python runtime executing the report",
                           version=os.sys.version.split()[0]),
        },
        "service_manager": probe_service_manager(root, lookup=lookup, runner=runner),
        "systemd_analyze": probe_version_command("systemd-analyze", lookup=lookup, runner=runner),
        "identities": identity,
        "paths": paths,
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
