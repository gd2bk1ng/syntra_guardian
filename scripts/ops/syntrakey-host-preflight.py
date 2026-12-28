#!/usr/bin/env python3
"""Read-only SyntraKey Linux host preflight.

This tool inspects the reference deployment only. It never creates users,
groups, directories, files, sockets, or service-manager state.
"""
from __future__ import annotations

import grp
import os
import pwd
import stat
import sys
import tomllib
from pathlib import Path

SERVICE_USER = "syntra-guardian-auth"
IPC_GROUP = "syntra-guardian-ipc"
CONFIG = Path("/etc/syntra-guardian/rp-service.toml")
STATE = Path("/var/lib/syntra-guardian-auth")
RUNTIME = Path("/run/syntra-guardian-auth")
EXECUTABLE = Path("/usr/libexec/syntra-guardian/syntrakey-rp-service")
UNIT_CANDIDATES = (
    Path("/etc/systemd/system/syntrakey-rp-service.service"),
    Path("/usr/lib/systemd/system/syntrakey-rp-service.service"),
)
MAX_CONFIG_BYTES = 4096

failures = 0
warnings = 0


def report(level: str, message: str) -> None:
    global failures, warnings
    print(f"{level}: {message}")
    if level == "FAIL":
        failures += 1
    elif level == "WARN":
        warnings += 1


def check_directory(path: Path, *, uid: int, mode: int, label: str) -> None:
    try:
        if path.resolve(strict=True) != path:
            report("FAIL", f"{label} path contains a symbolic link: {path}")
            return
        info = path.lstat()
    except FileNotFoundError:
        report("FAIL", f"{label} is missing: {path}")
        return
    except (OSError, RuntimeError):
        report("FAIL", f"{label} cannot be inspected: {path}")
        return
    if not stat.S_ISDIR(info.st_mode):
        report("FAIL", f"{label} is not a real directory: {path}")
    elif info.st_uid != uid:
        report("FAIL", f"{label} has an unexpected owner: {path}")
    elif stat.S_IMODE(info.st_mode) != mode:
        report("FAIL", f"{label} has unexpected permissions: {path}")
    else:
        report("PASS", f"{label} owner and permissions are correct")


def check_regular_file(path: Path, *, uid: int, label: str, executable: bool = False) -> bool:
    try:
        if path.resolve(strict=True) != path:
            report("FAIL", f"{label} path contains a symbolic link: {path}")
            return False
        info = path.lstat()
    except FileNotFoundError:
        report("FAIL", f"{label} is missing: {path}")
        return False
    except (OSError, RuntimeError):
        report("FAIL", f"{label} cannot be inspected: {path}")
        return False
    valid = stat.S_ISREG(info.st_mode) and info.st_uid == uid and info.st_nlink == 1
    valid = valid and not (info.st_mode & 0o022)
    if executable:
        valid = valid and bool(info.st_mode & 0o111)
    if not valid:
        report("FAIL", f"{label} type, owner, link count, or permissions are unsafe: {path}")
        return False
    report("PASS", f"{label} type, owner, and permissions are safe")
    return True


def validate_config_identity(data: object, service_uid: int) -> tuple[bool, str]:
    """Validate the complete trusted-config schema and distinct non-root UIDs."""
    if not isinstance(data, dict) or set(data) != {"version", "agent_uid", "approval_uid"}:
        return False, "trusted configuration fields do not match the required schema"
    version = data["version"]
    agent_uid = data["agent_uid"]
    approval_uid = data["approval_uid"]
    if not all(type(value) is int for value in (version, agent_uid, approval_uid)):
        return False, "trusted configuration identity values must be integers"
    if version != 1:
        return False, "trusted configuration version is unsupported"
    if agent_uid <= 0 or approval_uid <= 0:
        return False, "trusted configuration client UIDs must be non-root positive integers"
    if len({service_uid, agent_uid, approval_uid}) != 3:
        return False, "trusted configuration service, agent, and approval UIDs must be distinct"
    return True, "trusted configuration schema and UID separation are valid"


def validate_client_principal(
    uid: int,
    service_uid: int,
    ipc_gid: int,
    *,
    user_lookup=None,
    groups_for_user=None,
) -> tuple[bool, str]:
    """Require one resolved, non-root client identity with IPC socket access."""
    if uid <= 0 or uid == service_uid:
        return False, "client UID must be positive, non-root, and distinct from the service UID"
    if ipc_gid <= 0:
        return False, "dedicated IPC group must not be the root group"
    if user_lookup is None:
        user_lookup = pwd.getpwuid
    if groups_for_user is None:
        groups_for_user = os.getgrouplist
    try:
        account = user_lookup(uid)
    except (KeyError, OSError, OverflowError, ValueError):
        return False, "client UID does not resolve through the local account service"
    if getattr(account, "pw_uid", None) != uid:
        return False, "client UID resolves to an unexpected account record"
    name = getattr(account, "pw_name", None)
    primary_gid = getattr(account, "pw_gid", None)
    if not isinstance(name, str) or not name or type(primary_gid) is not int or primary_gid < 0:
        return False, "client account record is incomplete or invalid"
    try:
        effective_gids = groups_for_user(name, primary_gid)
    except (KeyError, OSError, OverflowError, ValueError):
        return False, "client supplementary group membership could not be established"
    if not isinstance(effective_gids, (list, tuple, set)) or any(
        type(gid) is not int or gid < 0 for gid in effective_gids
    ):
        return False, "client supplementary group result is invalid"
    if ipc_gid not in effective_gids:
        return False, "client is not a member of the dedicated IPC group"
    return True, "client account and IPC-group membership are valid"


def check_config(service_uid: int, ipc_gid: int) -> None:
    parent = CONFIG.parent
    try:
        parent_info = parent.lstat()
    except (OSError, RuntimeError):
        report("FAIL", f"configuration directory is unavailable: {parent}")
        return
    if (not stat.S_ISDIR(parent_info.st_mode) or parent_info.st_uid != 0
            or parent_info.st_mode & 0o022 or parent.resolve(strict=True) != parent):
        report("FAIL", "configuration directory ownership or permissions are unsafe")
        return
    if not check_regular_file(CONFIG, uid=0, label="trusted configuration"):
        return
    try:
        before = CONFIG.lstat()
        if (not stat.S_ISREG(before.st_mode) or before.st_uid != 0
                or before.st_nlink != 1 or before.st_mode & 0o022
                or before.st_size > MAX_CONFIG_BYTES):
            report("FAIL", "trusted configuration type, owner, link count, size, or permissions are unsafe")
            return
        flags = os.O_RDONLY | getattr(os, "O_CLOEXEC", 0) | getattr(os, "O_NOFOLLOW", 0)
        fd = os.open(CONFIG, flags)
        with os.fdopen(fd, "rb") as handle:
            after = os.fstat(handle.fileno())
            if (not stat.S_ISREG(after.st_mode) or after.st_uid != 0
                    or after.st_nlink != 1 or after.st_dev != before.st_dev
                    or after.st_ino != before.st_ino or after.st_mode & 0o022
                    or after.st_size > MAX_CONFIG_BYTES):
                report("FAIL", "trusted configuration changed during inspection")
                return
            raw = handle.read(MAX_CONFIG_BYTES + 1)
        if len(raw) > MAX_CONFIG_BYTES:
            report("FAIL", "trusted configuration exceeds the size limit")
            return
        data = tomllib.loads(raw.decode("utf-8"))
    except (OSError, UnicodeError, tomllib.TOMLDecodeError):
        report("FAIL", "trusted configuration cannot be safely parsed")
        return
    valid, reason = validate_config_identity(data, service_uid)
    if not valid:
        report("FAIL", reason)
        return
    agent_uid = data["agent_uid"]
    approval_uid = data["approval_uid"]
    for uid, label in ((agent_uid, "agent"), (approval_uid, "approval client")):
        valid, reason = validate_client_principal(uid, service_uid, ipc_gid)
        if not valid:
            report("FAIL", f"{label} identity or IPC access is invalid: {reason}")
        else:
            report("PASS", f"{label} local identity and IPC-group membership are valid")
    report("PASS", "trusted configuration schema and UID separation are valid")


def main() -> int:
    try:
        service = pwd.getpwnam(SERVICE_USER)
    except KeyError:
        report("FAIL", f"required service account is missing: {SERVICE_USER}")
        service = None
    try:
        group = grp.getgrnam(IPC_GROUP)
    except KeyError:
        report("FAIL", f"required IPC group is missing: {IPC_GROUP}")
        group = None

    if service is not None and group is not None:
        if service.pw_uid == 0 or service.pw_gid != group.gr_gid or group.gr_gid == 0:
            report("FAIL", "service account must be non-root and use a dedicated non-root IPC group")
        else:
            report("PASS", "service account and IPC group identities are valid")
        check_config(service.pw_uid, group.gr_gid)
        check_directory(STATE, uid=service.pw_uid, mode=0o700, label="persistent state directory")
        check_directory(RUNTIME, uid=service.pw_uid, mode=0o2750, label="runtime directory")
    else:
        report("WARN", "identity-dependent checks were skipped")

    check_regular_file(EXECUTABLE, uid=0, label="installed service executable", executable=True)

    installed_unit = None
    for candidate in UNIT_CANDIDATES:
        try:
            candidate.lstat()
        except FileNotFoundError:
            continue
        except OSError:
            report("FAIL", "systemd unit path cannot be inspected")
            break
        installed_unit = candidate
        break
    if installed_unit is None:
        report("WARN", "systemd unit is not installed in a standard unit directory")
    else:
        check_regular_file(installed_unit, uid=0, label="installed systemd unit")

    if failures:
        report("SUMMARY", f"{failures} failure(s), {warnings} warning(s); no changes were made")
        return 1
    report("SUMMARY", f"preflight passed with {warnings} warning(s); no changes were made")
    return 0


if __name__ == "__main__":
    if os.name != "posix" or not hasattr(os, "geteuid"):
        print("FAIL: this preflight requires a Linux/POSIX host", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(main())
