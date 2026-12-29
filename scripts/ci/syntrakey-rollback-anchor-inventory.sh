#!/usr/bin/env bash
#
# Read-only hardware inventory for the future SyntraKey rollback-anchor adapter.
# This script never provisions, clears, defines, reads, or writes TPM NV data.
#
set -euo pipefail

if [[ "${1:-}" == "--help" ]]; then
  cat <<'HELP'
Usage: syntrakey-rollback-anchor-inventory.sh

Collect a read-only snapshot of OS/kernel identity, TPM device-node presence and
permissions, TPM sysfs version fields, and (when tpm2-tools is already installed)
selected TPM fixed/variable properties.

No tools are installed. No TPM keys, PCR values, NV index contents, serial
numbers, or unique device secrets are read. No TPM state or files are modified.
Run separately on the actual Debian 13 development target and the separate
Syntra OS test installation; do not substitute an unrelated remote-device
inventory.
HELP
  exit 0
fi

if [[ "$#" -ne 0 ]]; then
  echo "error: this inventory helper accepts no arguments; see --help" >&2
  exit 2
fi

SYSFS_ROOT="${SYNTRAKEY_SYSFS_ROOT:-/sys}"
DEV_ROOT="${SYNTRAKEY_DEV_ROOT:-/dev}"

printf '%s\n' "SyntraKey rollback-anchor host inventory"
printf '%s\n' "Mode: READ ONLY — no provisioning, NV reads/writes, installs, or configuration changes"
printf '\n'

if [[ -r /etc/os-release ]]; then
  printf '%s\n' "[Operating system]"
  awk -F= '
    $1 == "PRETTY_NAME" || $1 == "ID" || $1 == "VERSION_ID" {
      value = substr($0, index($0, "=") + 1)
      gsub(/^"/, "", value)
      gsub(/"$/, "", value)
      printf "%s=%s\n", $1, value
    }
  ' /etc/os-release
else
  printf '%s\n' "OS release file: unavailable"
fi
printf 'kernel=%s\n' "$(uname -srm 2>/dev/null || printf 'unavailable')"
printf '\n'

printf '%s\n' "[TPM device nodes]"
shopt -s nullglob
device_nodes=("$DEV_ROOT"/tpm0 "$DEV_ROOT"/tpmrm0)
found_device=0
for device in "${device_nodes[@]}"; do
  if [[ -e "$device" ]]; then
    found_device=1
    if stat_output=$(stat -c 'path=%n type=%F mode=%a owner=%U group=%G' "$device" 2>&1); then
      printf '%s\n' "$stat_output"
    else
      printf 'path=%s stat=unavailable (%s)\n' "$device" "$stat_output"
    fi
  fi
done
if [[ "$found_device" -eq 0 ]]; then
  printf '%s\n' "No /dev/tpm0 or /dev/tpmrm0 node found under the selected device root."
fi
printf '\n'

printf '%s\n' "[TPM sysfs version]"
found_sysfs=0
for tpm_dir in "$SYSFS_ROOT"/class/tpm/tpm*; do
  [[ -d "$tpm_dir" ]] || continue
  found_sysfs=1
  printf 'entry=%s\n' "${tpm_dir##*/}"
  for field in tpm_version_major tpm_version_minor; do
    if [[ -r "$tpm_dir/$field" ]]; then
      printf '%s=%s\n' "$field" "$(tr -d '\n' < "$tpm_dir/$field")"
    else
      printf '%s=unavailable\n' "$field"
    fi
  done
done
if [[ "$found_sysfs" -eq 0 ]]; then
  printf '%s\n' "No TPM sysfs entries found under the selected sysfs root."
fi
printf '\n'

printf '%s\n' "[TPM capability properties]"
if [[ "$found_device" -eq 0 ]]; then
  printf '%s\n' "Skipped: no TPM device node was found."
elif ! command -v tpm2_getcap >/dev/null 2>&1; then
  printf '%s\n' "Skipped: tpm2-tools is not installed; this helper will not install it."
elif ! command -v timeout >/dev/null 2>&1; then
  printf '%s\n' "Skipped: timeout utility is unavailable; refusing an unbounded TPM query."
else
  for capability in properties-fixed properties-variable; do
    printf '%s\n' "query=$capability (read-only TPM2_GetCapability)"
    if output=$(timeout 5s tpm2_getcap "$capability" 2>&1); then
      filtered=$(printf '%s\n' "$output" | grep -E 'TPM2_PT_(MANUFACTURER|VENDOR_STRING|FIRMWARE_VERSION|FAMILY_INDICATOR|LEVEL|REVISION|MAX_COMMAND_SIZE|MAX_RESPONSE_SIZE|NV_|PERMANENT|STARTUP_CLEAR)' || true)
      if [[ -n "$filtered" ]]; then
        printf '%s\n' "$filtered"
      else
        printf '%s\n' "No selected capability properties were returned."
      fi
    else
      status=$?
      printf 'query_status=%s\n' "$status"
      printf '%s\n' "$output"
    fi
  done
fi

printf '\n'
printf '%s\n' "Inventory complete. This report does not prove atomic NV semantics, freshness, reset resistance, or suitability as a rollback anchor."
