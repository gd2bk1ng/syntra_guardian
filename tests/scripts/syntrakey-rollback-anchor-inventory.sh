#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SCRIPT="$ROOT/scripts/ci/syntrakey-rollback-anchor-inventory.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# TPM 2.0 path: bounded, read-only capability query remains supported.
TPM2="$TMP/tpm2"
mkdir -p "$TPM2/sys/class/tpm/tpm0" "$TPM2/dev" "$TPM2/bin"
printf '2\n' > "$TPM2/sys/class/tpm/tpm0/tpm_version_major"
printf '0\n' > "$TPM2/sys/class/tpm/tpm0/tpm_version_minor"
: > "$TPM2/dev/tpmrm0"

cat > "$TPM2/bin/tpm2_getcap" <<'MOCK'
#!/usr/bin/env bash
case "${1:-}" in
  properties-fixed)
    printf '%s\n' 'TPM2_PT_MANUFACTURER: 0x49424d00' 'TPM2_PT_FIRMWARE_VERSION_1: 0x00010002'
    ;;
  properties-variable)
    printf '%s\n' 'TPM2_PT_NV_BUFFER_MAX: 0x00000400' 'TPM2_PT_NV_INDEX_MAX: 0x00000100'
    ;;
  *)
    exit 2
    ;;
esac
MOCK
chmod +x "$TPM2/bin/tpm2_getcap"

TPM2_OUTPUT="$(PATH="$TPM2/bin:/usr/bin:/bin" \
  SYNTRAKEY_SYSFS_ROOT="$TPM2/sys" \
  SYNTRAKEY_DEV_ROOT="$TPM2/dev" \
  bash "$SCRIPT")"

grep -q 'mode=' <<< "$TPM2_OUTPUT"
grep -q 'tpm_version_major=2' <<< "$TPM2_OUTPUT"
grep -q 'tpm_generation=2.0' <<< "$TPM2_OUTPUT"
grep -q 'TPM2_PT_MANUFACTURER' <<< "$TPM2_OUTPUT"
grep -q 'TPM2_PT_NV_BUFFER_MAX' <<< "$TPM2_OUTPUT"
grep -q 'READ ONLY' <<< "$TPM2_OUTPUT"
grep -q 'does not prove atomic NV semantics' <<< "$TPM2_OUTPUT"

# TPM 1.2 path: run only the two documented read-only probes; reject all other tool calls.
TPM12="$TMP/tpm12"
mkdir -p "$TPM12/sys/class/tpm/tpm0" "$TPM12/dev" "$TPM12/bin"
printf '1\n' > "$TPM12/sys/class/tpm/tpm0/tpm_version_major"
printf '2\n' > "$TPM12/sys/class/tpm/tpm0/tpm_version_minor"
: > "$TPM12/dev/tpm0"
TPM12_MARKER="$TPM12/invoked"

cat > "$TPM12/bin/tcsd" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tcsd" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/tpm2_getcap" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm2_getcap" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/tpm_version" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm_version" >> "$TPM12_MARKER"
printf '%s\n' "TPM version: 1.2" "Manufacturer: MOCK"
MOCK

cat > "$TPM12/bin/tpm_nvinfo" <<'MOCK'
#!/usr/bin/env bash
if [[ "${1:-}" != "--list-only" ]]; then
  printf '%s\n' "unexpected tpm_nvinfo arguments" >&2
  exit 98
fi
printf '%s\n' "tpm_nvinfo --list-only" >> "$TPM12_MARKER"
printf '%s\n' "Defined NV index: 0x1000001"
MOCK

chmod +x "$TPM12/bin/"*

cat > "$TPM12/bin/tpm_nvread" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm_nvread" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/tpm_nvwrite" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm_nvwrite" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/tpm_nvdefine" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm_nvdefine" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/tpm_nvrelease" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm_nvrelease" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/tpm_clear" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm_clear" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/tpm_takeownership" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "tpm_takeownership" >> "$TPM12_MARKER"
exit 99
MOCK

cat > "$TPM12/bin/dpkg-query" <<'MOCK'
#!/usr/bin/env bash
last_argument=""
for argument in "$@"; do
  last_argument="$argument"
done
case "$last_argument" in
  trousers|tpm-tools)
    printf '%s' 'installed'
    ;;
  *)
    exit 1
    ;;
esac
MOCK
chmod +x "$TPM12/bin/dpkg-query"

TPM12_OUTPUT="$(PATH="$TPM12/bin:/usr/bin:/bin" \
  TPM12_MARKER="$TPM12_MARKER" \
  SYNTRAKEY_SYSFS_ROOT="$TPM12/sys" \
  SYNTRAKEY_DEV_ROOT="$TPM12/dev" \
  bash "$SCRIPT")"

grep -q 'tpm_generation=1.2' <<< "$TPM12_OUTPUT"
grep -q 'package=trousers status=installed' <<< "$TPM12_OUTPUT"
grep -q 'package=tpm-tools status=installed' <<< "$TPM12_OUTPUT"
grep -q 'tool=tpm_nvinfo status=available' <<< "$TPM12_OUTPUT"
grep -q 'TPM2_GetCapability skipped' <<< "$TPM12_OUTPUT"
grep -q 'Manufacturer: MOCK' <<< "$TPM12_OUTPUT"
grep -q 'tpm_nvinfo --list-only' <<< "$TPM12_OUTPUT"
grep -q 'Defined NV index: 0x1000001' <<< "$TPM12_OUTPUT"
EXPECTED_MARKER="$(printf 'tpm_version\ntpm_nvinfo --list-only')"
[[ "$(cat "$TPM12_MARKER")" == "$EXPECTED_MARKER" ]]

HELP_OUTPUT="$(bash "$SCRIPT" --help)"
grep -q 'Usage:' <<< "$HELP_OUTPUT"

if bash "$SCRIPT" unexpected >/dev/null 2>&1; then
  echo "inventory helper unexpectedly accepted an argument" >&2
  exit 1
fi

printf '%s\n' "read-only anchor inventory helper tests passed"
