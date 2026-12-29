#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SCRIPT="$ROOT/scripts/ci/syntrakey-rollback-anchor-inventory.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

mkdir -p "$TMP/sys/class/tpm/tpm0" "$TMP/dev" "$TMP/bin"
printf '2\n' > "$TMP/sys/class/tpm/tpm0/tpm_version_major"
printf '0\n' > "$TMP/sys/class/tpm/tpm0/tpm_version_minor"
: > "$TMP/dev/tpmrm0"

cat > "$TMP/bin/tpm2_getcap" <<'MOCK'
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
chmod +x "$TMP/bin/tpm2_getcap"

OUTPUT="$(PATH="$TMP/bin:/usr/bin:/bin" \
  SYNTRAKEY_SYSFS_ROOT="$TMP/sys" \
  SYNTRAKEY_DEV_ROOT="$TMP/dev" \
  bash "$SCRIPT")"

grep -q 'mode=' <<< "$OUTPUT"
grep -q 'tpm_version_major=2' <<< "$OUTPUT"
grep -q 'TPM2_PT_MANUFACTURER' <<< "$OUTPUT"
grep -q 'TPM2_PT_NV_BUFFER_MAX' <<< "$OUTPUT"
grep -q 'READ ONLY' <<< "$OUTPUT"
grep -q 'does not prove atomic NV semantics' <<< "$OUTPUT"

HELP_OUTPUT="$(bash "$SCRIPT" --help)"
grep -q 'Usage:' <<< "$HELP_OUTPUT"

if bash "$SCRIPT" unexpected >/dev/null 2>&1; then
  echo "inventory helper unexpectedly accepted an argument" >&2
  exit 1
fi

printf '%s\n' "read-only anchor inventory helper tests passed"
