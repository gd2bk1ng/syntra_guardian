# SyntraKey rollback-anchor host inventory

**Status:** Read-only evidence collection helper. It does not select a backend and does not implement rollback protection.

The next anti-rollback design step is to verify the hardware capabilities on the actual target. The development environment and the bootable Syntra OS test installation are separate environments. Run the inventory on each machine independently and label the output by environment. Do not substitute an offline Remote Desktop Commander device report for the active development host.

## Run

From the repository root on Debian 13:

    bash scripts/ci/syntrakey-rollback-anchor-inventory.sh

The script runs without root where permissions allow. It reports the OS/kernel, presence and access metadata of `/dev/tpm0` and `/dev/tpmrm0`, TPM sysfs version fields, and selected TPM fixed/variable properties when `tpm2_getcap` is already installed.

The helper does not install software. If `tpm2-tools` is missing or the TPM node is unavailable/inaccessible, it reports the limitation and stops the capability probe. It does not run provisioning, hierarchy, key, PCR, NV-read, NV-write, clear, or ownership-change commands.

## Data intentionally excluded

The report omits device serial numbers, EK/AK public areas, key handles, PCR contents, NV index contents, unique identifiers, and secret material. Review output before sharing it outside the engineering team.

## Important interpretation

- A device node proves only that a driver exposed an interface; it does not prove TPM 2.0 features or a secure atomic checkpoint interface.
- `tpm2_getcap` output is a read-only capability observation, not proof of durability under power loss, access isolation, reset resistance, or atomic multi-step updates.
- A TPM NV counter alone is not a valid rollback anchor. The complete pending/commit/readback/recovery contract in `SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md` must be demonstrated by a backend.
- Missing hardware, permissions, tools, or capabilities must not trigger an automatic fallback to local SQLite-only operation when rollback protection is required.

Do not provision or define NV indices during this inventory phase.
