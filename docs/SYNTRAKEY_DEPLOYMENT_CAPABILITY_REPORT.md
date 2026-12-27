# SyntraKey Deployment Capability Report

Status: **read-only diagnostic implementation; not a deployment acceptance result**

The `scripts/ops/syntrakey-deployment-capabilities.py` utility emits a versioned JSON report for the current Linux host. It complements the focused host preflight; it does not replace it.

## Reporting semantics

Every probe uses one of four states:

- `detected`: evidence of presence, but not enough to establish operational readiness.
- `verified`: the specific, narrow property named by the probe was successfully observed.
- `unsupported`: a required reference capability/resource is absent, disabled, or incompatible with the current reference contract.
- `unknown`: the probe could not establish the property. Unknown is never a pass.

The report covers OS release metadata, systemd runtime/version detection, required service account and IPC group, reference configuration/state/runtime/executable path metadata, and AppArmor/SELinux status. It also reports the `systemd-analyze` version utility separately from feature-level security support. It classifies Debian 13, Ubuntu, Linux Mint, Fedora, openSUSE Leap/Tumbleweed, and Arch as members of the initial compatibility target matrix; Debian versions other than 13 and distributions outside that matrix are reported as outside scope. Matrix membership is not evidence of tested support or a release compatibility claim.

A detected systemd binary without the active runtime marker is not reported as an active systemd host. A symlinked runtime marker or parent component is treated as unknown rather than accepted as proof of an active manager. Path probes reject symlinked or non-directory parent components as well as a symlink at the final resource path. Root-owned files and executables must also have a single hard link, no group/world write permission, and no setuid/setgid mode bits. A non-reference service manager is reported as unsupported until a separate adapter and acceptance suite exist. AppArmor is verified only when the kernel interface is enabled and at least one loaded profile reports enforce mode. SELinux is verified only when its enforcing interface reports `1`. Missing interfaces remain unknown, not passed. Systemd directive-level support/effective sandboxing remains unknown until native unit acceptance; a version string alone is insufficient.

## Safety and limitations

- Read-only: no account/group changes, filesystem creation/deletion, chmod/chown, repair, service start/stop/reload, or persistent-store access.
- Version probes invoke only a selected absolute executable that is root-owned, regular, single-linked, executable, not group/world-writable, not setuid/setgid, and located beneath root-owned non-writable directories. They use only `--version`, are bounded by a three-second timeout, and receive no shell or stdin. An untrusted PATH result is rejected without execution.
- JSON contains status and bounded diagnostic details, not trusted configuration contents or credential material.
- `--root` supports isolated filesystem fixtures; it does not chroot and must not be treated as a sandbox.
- `verified` applies only to the property explicitly probed. It does not prove that the RP service can safely start, that systemd directives are enforced, that MAC policy permits only intended actions, or that authorization is safe.
- The existing host preflight remains the more focused check for configuration file race defenses and complete pre-start resource validation.
- Native Debian 13 VM/host acceptance remains outstanding. Other target distributions also require their own native acceptance before support can be claimed.

Example:

```sh
python3 scripts/ops/syntrakey-deployment-capabilities.py
```

This report does not authorize privileged provisioning, service activation, authentication, approval confirmation, grant issuance, browser ingress, or side-effect dispatch.
