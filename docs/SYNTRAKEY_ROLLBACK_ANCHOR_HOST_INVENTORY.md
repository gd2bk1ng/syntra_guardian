# SyntraKey rollback-anchor host inventory

**Status:** Read-only evidence collection helper. It does not select a backend and does not implement rollback protection.

The next anti-rollback design step is to verify the hardware capabilities on the actual target. The development environment and the bootable Syntra OS test installation are separate environments. Run the inventory on each machine independently and label the output by environment. Do not substitute an offline Remote Desktop Commander device report for the active development host.

## Run

From the repository root on Debian 13:

    bash scripts/ci/syntrakey-rollback-anchor-inventory.sh

The script runs without root where permissions allow. It reports the OS/kernel, presence and access metadata of `/dev/tpm0` and `/dev/tpmrm0`, TPM sysfs version fields, and tooling appropriate to the detected generation. It refuses generation-specific probing when the sysfs generation is absent or ambiguous.

For TPM 1.2, the helper reports only whether the `trousers`/`tpm-tools` packages and selected executables (`tcsd`, `tpm_version`, and `tpm_nvinfo`) are present. It does not invoke those executables, start the TSS daemon, or access NV indices. For TPM 2.0, it runs only selected `tpm2_getcap` fixed/variable property queries, each bounded by five seconds, when `tpm2-tools` is already installed. It never installs packages.

The helper does not run provisioning, hierarchy, key, PCR, NV-read, NV-write, clear, or ownership-change commands. In particular, availability of `tpm-tools` is not permission to use its state-changing commands.

## Data intentionally excluded

The report omits device serial numbers, EK/AK public areas, key handles, PCR contents, NV index contents, unique identifiers, and secret material. Review output before sharing it outside the engineering team.

## Important interpretation

- A device node proves only that a driver exposed an interface; it does not prove a usable secure atomic checkpoint interface.
- A sysfs major version of `1` selects the TPM 1.2 reporting path; a major version of `2` selects the TPM 2.0 reporting path. Unknown or multiple device generations are not probed automatically.
- TPM 1.2 `tpm_version` and `tpm_nvinfo --list-only` results, package/tool availability, and TPM 2.0 `tpm2_getcap` output are read-only observations, not proof of durability under power loss, access isolation, reset resistance, or atomic multi-step updates.
- `tpm_nvinfo --list-only` reports index identifiers, not contents or authorization values. It does not reveal whether a proposed counter backend can atomically bind an evidence digest.
- Debian 13's `tpm-tools` package contains state-changing utilities as well as inspection utilities. Do not invoke TPM clear, ownership, NV define/release, or NV write operations during inventory.
- A TPM NV counter alone is not a valid rollback anchor. The complete pending/commit/readback/recovery contract in `SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md` must be demonstrated by a backend.
- Missing hardware, permissions, tools, or capabilities must not trigger an automatic fallback to local SQLite-only operation when rollback protection is required.

Do not provision or define NV indices during this inventory phase.

## TPM 1.2 read-only query references

- [`tpm_version(1)`](https://manpages.debian.org/trixie/tpm-tools/tpm_version.1.en.html) reports TPM version and manufacturer information.
- [`tpm_nvinfo(8)`](https://manpages.debian.org/trixie/tpm-tools/tpm_nvinfo.8.en.html) supports `--list-only` to list defined NV area identifiers without displaying detailed area information.

These commands are diagnostic only. No command in this inventory creates a monotonic counter or reads/writes NV index contents.


## TPM 1.2 monotonic-counter capability probe — development only

The repository is developing a small C probe against the TrouSerS TSS 1.2 API. It requests only these \`TSS_TPMCAP_PROPERTY\` values through \`Tspi_TPM_GetCapability\`:

- \`TSS_TPMCAP_PROP_COUNTERS\` (\`0x24\`): currently available monotonic counters.
- \`TSS_TPMCAP_PROP_MAXCOUNTERS\` (\`0x25\`): maximum counter count supported by the TPM.
- \`TSS_TPMCAP_PROP_ACTIVECOUNTER\` (\`0x26\`): active counter identifier, or \`0xffffffff\` when none is active.
- \`TSS_TPMCAP_PROP_MIN_COUNTER\` (\`0x27\`): minimum interval between increments, in tenths of a second.

The probe's allowed TSS API surface is restricted to context creation, local context connection, TPM-object retrieval, \`Tspi_TPM_GetCapability\`, response-memory release, and context close. It contains no counter creation/increment, NV read/write/define/release, clear, ownership, daemon-start, shell-spawn, or direct TPM-device calls. Its mock test checks the exact four capability identifiers and rejects any additional TSS API calls.

**Execution boundary:** this executable is not part of the host inventory helper and must not be run against a physical TPM until a separate service-lifecycle review is complete. It requires an already-running local TrouSerS daemon, does not start or configure that daemon, and must be externally bounded (five seconds). No package installation or physical probe is authorized by adding this source file. CI compiles it against the actual \`libtspi-dev\` headers and links only the deterministic mock; no TPM or daemon is required.

These capabilities are diagnostic only. Their presence does not establish a durable monotonic counter protocol, atomic digest binding, reset resistance, or suitability as SyntraKey's independent rollback anchor.
