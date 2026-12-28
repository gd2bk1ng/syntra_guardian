#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "\${BASH_SOURCE[0]}")/../.." && pwd)"
UNIT="$ROOT/syntrakey/rp-service/syntrakey-rp-service.service"
SERVICE="$ROOT/syntrakey/rp-service/service.rs"
TRANSPORT="$ROOT/syntrakey/rp-service/linux_transport.rs"
MAIN="$ROOT/syntrakey/rp-service/main.rs"

test -f "$UNIT"
test -f "$SERVICE"
test -f "$TRANSPORT"
test -f "$MAIN"

python3 - "$UNIT" "$SERVICE" "$TRANSPORT" "$MAIN" <<'PY'
import pathlib
import sys

unit_path, service_path, transport_path, main_path = map(pathlib.Path, sys.argv[1:])
raw = unit_path.read_text(encoding="utf-8")

# Parse the simple, single-value directives used by this unit and reject
# duplicate keys so a later override cannot silently weaken the contract.
sections = {}
section = None
for number, line in enumerate(raw.splitlines(), 1):
    line = line.strip()
    if not line or line.startswith(("#", ";")):
        continue
    if line.startswith("[") and line.endswith("]"):
        section = line[1:-1]
        sections.setdefault(section, {})
        continue
    if "=" not in line or section is None:
        raise SystemExit(f"invalid systemd unit syntax at line {number}")
    key, value = (part.strip() for part in line.split("=", 1))
    if key in sections[section]:
        raise SystemExit(f"duplicate directive {section}.{key}")
    sections[section][key] = value

service = sections.get("Service", {})
expected = {
    "User": "syntra-guardian-auth",
    "Group": "syntra-guardian-ipc",
    "UMask": "0007",
    "RuntimeDirectory": "syntra-guardian-auth",
    "StateDirectory": "syntra-guardian-auth",
    "StateDirectoryMode": "0700",
    "RuntimeDirectoryMode": "2750",
    "NoNewPrivileges": "true",
    "PrivateTmp": "true",
    "PrivateDevices": "true",
    "ProtectSystem": "strict",
    "ProtectHome": "true",
    "ProtectKernelTunables": "true",
    "ProtectKernelModules": "true",
    "ProtectControlGroups": "true",
    "LockPersonality": "true",
    "MemoryDenyWriteExecute": "true",
    "RestrictAddressFamilies": "AF_UNIX",
    "RestrictSUIDSGID": "true",
    "CapabilityBoundingSet": "",
    "AmbientCapabilities": "",
    "ReadWritePaths": "/run/syntra-guardian-auth",
}
for key, value in expected.items():
    if service.get(key) != value:
        raise SystemExit(f"unit contract mismatch: Service.{key}")

exec_start = service.get("ExecStart", "")
if exec_start != "/usr/libexec/syntra-guardian/syntrakey-rp-service":
    raise SystemExit("unexpected ExecStart path")

source = service_path.read_text(encoding="utf-8")
transport = transport_path.read_text(encoding="utf-8")
main = main_path.read_text(encoding="utf-8")
source_expectations = [
    '"/etc/syntra-guardian/rp-service.toml"',
    '"/var/lib/syntra-guardian-auth"',
    '"/run/syntra-guardian-auth"',
]
for value in source_expectations:
    if value not in source:
        raise SystemExit(f"deployment path contract missing from service.rs: {value}")
if "Permissions::from_mode(0o660)" not in transport:
    raise SystemExit("Linux transport socket mode contract changed")
if "PeerCredentials" not in transport or "credentials.uid()" not in transport:
    raise SystemExit("Linux transport kernel peer-UID verification missing")
if "authorization_enabled=false" in main:
    raise SystemExit("unexpected source-level authorization marker")
if "authorization remains disabled" not in main or "NON-AUTHORIZING mode" not in main:
    raise SystemExit("non-authorizing startup boundary not visible in main.rs")

print("Debian 13 SyntraKey systemd unit/source contract: PASS")
PY

# Verify the unit with systemd's own parser in an isolated filesystem root.
# The placeholder executable is only for unit verification; this does not
# install or start the service and is not runtime deployment evidence.
VERIFY_ROOT="$(mktemp -d)"
cleanup() { rm -rf "$VERIFY_ROOT"; }
trap cleanup EXIT
install -D -m 0644 "$UNIT" "$VERIFY_ROOT/etc/systemd/system/syntrakey-rp-service.service"
install -D -m 0755 /bin/true "$VERIFY_ROOT/usr/libexec/syntra-guardian/syntrakey-rp-service"

# systemd-analyze resolves implicit/default target dependencies from the
# verification root. Supply the actual Trixie target unit files without
# starting a manager or copying host runtime state.
for target in sysinit.target local-fs.target multi-user.target; do
  install -D -m 0644 "/usr/lib/systemd/system/$target" \
    "$VERIFY_ROOT/usr/lib/systemd/system/$target"
done

# Populate only the disposable verification root's account databases.
# Never call groupadd/useradd against the host's /etc account databases.
install -D -m 0644 /dev/null "$VERIFY_ROOT/etc/passwd"
install -D -m 0644 /dev/null "$VERIFY_ROOT/etc/group"
install -D -m 0640 /dev/null "$VERIFY_ROOT/etc/shadow"
install -D -m 0640 /dev/null "$VERIFY_ROOT/etc/gshadow"
if [[ -f /etc/login.defs ]]; then
  install -D -m 0644 /etc/login.defs "$VERIFY_ROOT/etc/login.defs"
fi
if [[ -f /etc/default/useradd ]]; then
  install -D -m 0644 /etc/default/useradd "$VERIFY_ROOT/etc/default/useradd"
fi

host_account_db_before="$(
  sha256sum /etc/passwd /etc/group /etc/shadow /etc/gshadow | sha256sum | awk '{print $1}'
)"

groupadd --root "$VERIFY_ROOT" --system syntra-guardian-ipc
useradd --root "$VERIFY_ROOT" --system --no-create-home \
  --shell /usr/sbin/nologin --gid syntra-guardian-ipc syntra-guardian-auth

grep -q '^syntra-guardian-ipc:' "$VERIFY_ROOT/etc/group"
ipc_gid="$(awk -F: '$1 == "syntra-guardian-ipc" { print $3 }' "$VERIFY_ROOT/etc/group")"
test -n "$ipc_gid"
awk -F: -v gid="$ipc_gid" \
  '$1 == "syntra-guardian-auth" && $4 == gid && $7 == "/usr/sbin/nologin" { found=1 } END { exit !found }' \
  "$VERIFY_ROOT/etc/passwd"

host_account_db_after="$(
  sha256sum /etc/passwd /etc/group /etc/shadow /etc/gshadow | sha256sum | awk '{print $1}'
)"
if [[ "$host_account_db_before" != "$host_account_db_after" ]]; then
  echo "ERROR: systemd verification changed the host account databases" >&2
  exit 1
fi

systemd-analyze verify --root="$VERIFY_ROOT" syntrakey-rp-service.service

echo "Disposable account fixture: PASS"
echo "Host account database preservation: PASS"
echo "Debian 13 systemd unit verification: PASS"
