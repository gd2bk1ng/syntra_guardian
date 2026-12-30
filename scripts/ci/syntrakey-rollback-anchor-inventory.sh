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
permissions, TPM sysfs version fields, and generation-specific tooling status.

For TPM 1.2, report whether the Debian TrouSerS/tpm-tools packages and
selected tools are present. When available, run only tpm_version and
tpm_nvinfo --list-only; each query is bounded by five seconds. These commands
do not provision, write, or read NV index contents. The helper never starts
tcsd. For TPM 2.0, query selected fixed/variable properties only when
tpm2-tools is already installed; each query is bounded by five seconds.

No tools are installed. No TPM keys, PCR values, NV index contents, serial
numbers, or unique device secrets are read. No TPM state or files are modified.
Run separately on each target machine and label the output by environment.
HELP
  exit 0
fi

if [[ "$#" -ne 0 ]]; then
  echo "error: this inventory helper accepts no arguments; see --help" >&2
  exit 2
fi

SYSFS_ROOT="${SYNTRAKEY_SYSFS_ROOT:-/sys}"
DEV_ROOT="${SYNTRAKEY_DEV_ROOT:-/dev}"

find_tool() {
  local tool_name="$1"
  local candidate

  candidate="$(command -v "$tool_name" 2>/dev/null || true)"
  if [[ -n "$candidate" ]]; then
    printf '%s\n' "$candidate"
    return 0
  fi

  for candidate in \
    "/usr/sbin/$tool_name" "/usr/bin/$tool_name" \
    "/sbin/$tool_name" "/bin/$tool_name"; do
    if [[ -x "$candidate" ]]; then
      printf '%s\n' "$candidate"
      return 0
    fi
  done

  return 1
}

report_tool() {
  local tool_name="$1"
  local tool_path

  tool_path="$(find_tool "$tool_name" || true)"
  if [[ -n "$tool_path" ]]; then
    printf 'tool=%s status=available path=%s\n' "$tool_name" "$tool_path"
  else
    printf 'tool=%s status=unavailable\n' "$tool_name"
  fi
}

report_package() {
  local package_name="$1"
  local package_status="dpkg-query-unavailable"

  if command -v dpkg-query >/dev/null 2>&1; then
    package_status="$(dpkg-query -W -f='${db:Status-Status}' "$package_name" 2>/dev/null || true)"
    if [[ -z "$package_status" ]]; then
      package_status="not-installed"
    fi
  fi

  printf 'package=%s status=%s\n' "$package_name" "$package_status"
}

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
    if stat_output="$(stat -c 'path=%n type=%F mode=%a owner=%U group=%G' "$device" 2>&1)"; then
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
tpm_sysfs_count=0
detected_major=""
for tpm_dir in "$SYSFS_ROOT"/class/tpm/tpm*; do
  [[ -d "$tpm_dir" ]] || continue
  found_sysfs=1
  tpm_sysfs_count=$((tpm_sysfs_count + 1))
  printf 'entry=%s\n' "${tpm_dir##*/}"

  major_value=""
  for field in tpm_version_major tpm_version_minor; do
    if [[ -r "$tpm_dir/$field" ]]; then
      field_value="$(tr -d '\n' < "$tpm_dir/$field")"
      printf '%s=%s\n' "$field" "$field_value"
      if [[ "$field" == "tpm_version_major" ]]; then
        major_value="$field_value"
      fi
    else
      printf '%s=unavailable\n' "$field"
    fi
  done

  if [[ "$tpm_sysfs_count" -eq 1 ]]; then
    detected_major="$major_value"
  else
    detected_major=""
  fi
done
if [[ "$found_sysfs" -eq 0 ]]; then
  printf '%s\n' "No TPM sysfs entries found under the selected sysfs root."
fi
printf '\n'

printf '%s\n' "[Generation-specific tooling]"
if [[ "$found_device" -eq 0 ]]; then
  printf '%s\n' "Skipped: no TPM device node was found."
elif [[ "$tpm_sysfs_count" -ne 1 ]]; then
  printf '%s\n' "Skipped: TPM generation is unknown or multiple TPM sysfs entries exist; no generation-specific command will be sent."
elif [[ "$detected_major" == "1" ]]; then
  printf '%s\n' "tpm_generation=1.2"
  printf '%s\n' "TPM 1.2 read-only probe; no daemon start, provisioning, NV writes, or NV contents reads."
  report_package "trousers"
  report_package "tpm-tools"
  report_tool "tcsd"
  report_tool "tpm_version"
  report_tool "tpm_nvinfo"

  timeout_path="$(find_tool timeout || true)"
  if [[ -z "$timeout_path" ]]; then
    printf '%s\n' "Skipped TPM 1.2 read-only queries: timeout utility is unavailable."
  else
    tpm_version_path="$(find_tool tpm_version || true)"
    if [[ -z "$tpm_version_path" ]]; then
      printf '%s\n' "Skipped tpm_version: tool is unavailable."
    else
      printf '%s\n' "query=tpm_version (read-only version/manufacturer report; timeout=5s)"
      if output="$("$timeout_path" 5s "$tpm_version_path" 2>&1)"; then
        printf '%s\n' "$output"
      else
        status=$?
        printf 'tpm_version_status=%s\n' "$status"
        printf '%s\n' "$output"
      fi
    fi

    tpm_nvinfo_path="$(find_tool tpm_nvinfo || true)"
    if [[ -z "$tpm_nvinfo_path" ]]; then
      printf '%s\n' "Skipped tpm_nvinfo --list-only: tool is unavailable."
    else
      printf '%s\n' "query=tpm_nvinfo --list-only (NV index identifiers only; no NV contents read; timeout=5s)"
      if output="$("$timeout_path" 5s "$tpm_nvinfo_path" --list-only 2>&1)"; then
        printf '%s\n' "$output"
      else
        status=$?
        printf 'tpm_nvinfo_status=%s\n' "$status"
        printf '%s\n' "$output"
      fi
    fi
  fi

  printf '%s\n' "TPM2_GetCapability skipped: this is a TPM 1.2 device."
elif [[ "$detected_major" == "2" ]]; then
  printf '%s\n' "tpm_generation=2.0"
  tpm2_getcap_path="$(find_tool tpm2_getcap || true)"
  timeout_path="$(find_tool timeout || true)"

  if [[ -z "$tpm2_getcap_path" ]]; then
    printf '%s\n' "Skipped: tpm2-tools is not installed; this helper will not install it."
  elif [[ -z "$timeout_path" ]]; then
    printf '%s\n' "Skipped: timeout utility is unavailable; refusing an unbounded TPM query."
  else
    for capability in properties-fixed properties-variable; do
      printf '%s\n' "query=$capability (read-only TPM2_GetCapability; timeout=5s)"
      if output="$("$timeout_path" 5s "$tpm2_getcap_path" "$capability" 2>&1)"; then
        filtered="$(printf '%s\n' "$output" | grep -E 'TPM2_PT_(MANUFACTURER|VENDOR_STRING|FIRMWARE_VERSION|FAMILY_INDICATOR|LEVEL|REVISION|MAX_COMMAND_SIZE|MAX_RESPONSE_SIZE|NV_|PERMANENT|STARTUP_CLEAR)' || true)"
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
else
  printf 'tpm_generation=unknown (sysfs major=%s)\n' "${detected_major:-unavailable}"
  printf '%s\n' "Skipped: no generation-specific command will be sent to an unknown TPM."
fi

printf '\n'
printf '%s\n' "Inventory complete. This report does not prove atomic NV semantics, freshness, reset resistance, or suitability as a rollback anchor."
