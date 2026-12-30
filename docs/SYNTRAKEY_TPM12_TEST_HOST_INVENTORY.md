# SyntraKey TPM 1.2 test-host inventory

**Captured:** 2026-12-30 (reported during the SyntraKey hardware-discovery session).
**Environment:** Separate Debian 13 Syntra OS test installation; hostname syntra.
**Scope:** Read-only operating-system, kernel-log, sysfs and device-node observations.

This is the Syntra OS test host on the external-drive installation. It is not the active Debian 13 development host. Keep the two environments separate.

## Observed facts

| Property | Observation |
|---|---|
| Operating system | Debian GNU/Linux 13 (Trixie) |
| Kernel | Linux 6.12.117+deb13-amd64 x86_64 |
| TPM sysfs major | 1 |
| TPM sysfs minor | unavailable |
| Kernel driver identification | tpm_tis 00:05: 1.2 TPM (device-id 0x0, rev-id 78) |
| Device node | /dev/tpm0, character device |
| Device permissions | mode 660, owner tss, group root |
| TPM 2.0 tooling | tpm2-tools not installed at time of inventory |
| SMBIOS TPM detail utility | dmidecode not installed at time of inventory |

The sysfs generation field and kernel driver message independently identify this exposed device as **TPM 1.2**. The device-node observation is supporting evidence only; it is not a capability or suitability result.

## What this establishes

- The Syntra OS test machine exposes a TPM 1.2 interface through the Linux tpm_tis driver.
- The previously used inventory helper's tpm2_getcap branch was not applicable to this TPM generation.
- The host has not yet been inventoried for the presence of Debian's legacy trousers and tpm-tools packages.
- Manufacturer, firmware version, TPM ownership state, NV capacity/attributes, counter availability, reset behavior, and power-fail durability remain unverified.

## Tooling direction

Debian 13 provides the trousers package, an implementation of the TCG Software Stack intended to support TSS 1.1b and 1.2, and the tpm-tools package. Package availability is not evidence that the installed hardware supports the SyntraKey anchor protocol.

- [Debian 13 trousers package](https://packages.debian.org/trixie/amd64/trousers)
- [Debian 13 tpm-tools package](https://packages.debian.org/trixie/amd64/tpm-tools)

The tpm-tools package includes both inspection and state-changing utilities. In particular, do not invoke TPM clear, ownership, NV define, NV write, or NV release commands during discovery. Package installation and daemon activation are separate decisions; the inventory helper only reports package/tool availability and does not install packages or start tcsd.

## Security conclusion

**TPM 1.2 generation: VERIFIED. Rollback-anchor suitability: UNVERIFIED.**

This inventory does not prove that a monotonic counter exists or that a TPM 1.2 interface can implement SyntraKey's complete durable pending/commit/readback/recovery protocol. A counter by itself is insufficient. No TPM ownership change, NV provisioning, NV definition/release, or TPM write was performed or authorized by this inventory.

The active Debian 13 development host still requires its own separately labelled inventory.
