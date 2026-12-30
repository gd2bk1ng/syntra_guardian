#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SOURCE="$ROOT/scripts/ci/syntrakey-tpm12-capability-probe.c"
MOCK="$ROOT/tests/scripts/syntrakey-tpm12-capability-probe-mock.c"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

if ! command -v cc >/dev/null 2>&1; then
  echo "C compiler is required for the mocked TSS API test" >&2
  exit 1
fi
if [[ ! -r /usr/include/tss/tspi.h || ! -r /usr/include/tss/tss_defines.h ]]; then
  echo "libtspi-dev TSS 1.2 headers are required; no TPM daemon is needed" >&2
  exit 1
fi

cc -std=c11 -Wall -Wextra -Werror -Wformat=2 -pedantic \
  "$SOURCE" "$MOCK" -o "$TMP/syntrakey-tpm12-capability-probe"

# Keep the production probe's TSS surface allowlisted. This prevents accidental
# introduction of counter creation/increment, NV access, TPM clear/ownership,
# or other TSS operations without an intentional reviewed test change.
ACTUAL_TSS_CALLS="$(grep -oE 'Tspi_[[:alnum:]_]+[[:space:]]*\(' "$SOURCE" |
  sed -E 's/[[:space:]]*\($//' | sort -u)"
EXPECTED_TSS_CALLS="$(printf '%s\n' \
  Tspi_Context_Close \
  Tspi_Context_Connect \
  Tspi_Context_Create \
  Tspi_Context_FreeMemory \
  Tspi_Context_GetTpmObject \
  Tspi_TPM_GetCapability | sort -u)"
if [[ "$ACTUAL_TSS_CALLS" != "$EXPECTED_TSS_CALLS" ]]; then
  echo "unexpected TSS API surface:" >&2
  printf '%s\n' "$ACTUAL_TSS_CALLS" >&2
  exit 1
fi

if grep -En '\b(system|popen|fork|vfork|exec[a-zA-Z0-9_]*|ioctl|open|open64|socket|send|recv|read|write)[[:space:]]*\(' "$SOURCE"; then
  echo "probe must not spawn processes or access TPM device interfaces directly" >&2
  exit 1
fi

: > "$TMP/calls.log"
SYNTRAKEY_TSS_MOCK_LOG="$TMP/calls.log" \
  "$TMP/syntrakey-tpm12-capability-probe" > "$TMP/output.txt"

grep -Fq 'Mode: READ ONLY — Tspi_TPM_GetCapability only' "$TMP/output.txt"
grep -Fq 'available_counters=16909060' "$TMP/output.txt"
grep -Fq 'maximum_counters=67305985' "$TMP/output.txt"
grep -Fq 'active_counter_id=none' "$TMP/output.txt"
grep -Fq 'minimum_increment_interval_tenths_seconds=50' "$TMP/output.txt"

EXPECTED_CALLS="$(printf '%s\n' \
  'context_create' \
  'context_connect_local' \
  'context_get_tpm_object' \
  'get_capability:00000024' \
  'context_free_memory' \
  'get_capability:00000025' \
  'context_free_memory' \
  'get_capability:00000026' \
  'context_free_memory' \
  'get_capability:00000027' \
  'context_free_memory' \
  'context_close')"
if [[ "$(cat "$TMP/calls.log")" != "$EXPECTED_CALLS" ]]; then
  echo "unexpected TSS call sequence:" >&2
  cat "$TMP/calls.log" >&2
  exit 1
fi

: > "$TMP/calls-failure.log"
set +e
SYNTRAKEY_TSS_MOCK_LOG="$TMP/calls-failure.log" \
SYNTRAKEY_TSS_MOCK_FAIL_SUBCAP=00000026 \
  "$TMP/syntrakey-tpm12-capability-probe" > "$TMP/failure-output.txt" 2>&1
STATUS=$?
set -e
if [[ "$STATUS" -ne 1 ]]; then
  echo "expected one failed capability query to return status 1; got $STATUS" >&2
  cat "$TMP/failure-output.txt" >&2
  exit 1
fi
grep -Fq 'active_counter_id_status=tss-error' "$TMP/failure-output.txt"
grep -Fq 'get_capability:00000027' "$TMP/calls-failure.log"

: > "$TMP/help-calls.log"
SYNTRAKEY_TSS_MOCK_LOG="$TMP/help-calls.log" \
  "$TMP/syntrakey-tpm12-capability-probe" --help > "$TMP/help-output.txt"
grep -Fq 'Usage:' "$TMP/help-output.txt"
[[ ! -s "$TMP/help-calls.log" ]]

set +e
SYNTRAKEY_TSS_MOCK_LOG="$TMP/invalid-calls.log" \
  "$TMP/syntrakey-tpm12-capability-probe" unexpected >/dev/null 2>&1
STATUS=$?
set -e
[[ "$STATUS" -eq 2 ]]
[[ ! -e "$TMP/invalid-calls.log" ]]

printf '%s\n' "mocked TPM 1.2 capability probe tests passed"
