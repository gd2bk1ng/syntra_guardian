# SyntraKey Deployment Capability Report

Status: **read-only diagnostic implementation; not a deployment acceptance result**

The `scripts/ops/syntrakey-deployment-capabilities.py` utility emits a versioned JSON report for the current Linux host. It complements the focused host preflight; it does not replace it.

## Reporting semantics

Every probe uses one of four states:

- `detected`: evidence of presence, but not enough to establish operational readiness.
- `verified`: the specific, narrow property named by the probe was successfully observed.
- `unsupported`: a required reference capability/resource is absent, disabled, or incompatible with the current reference contract.
- `unknown`: the probe could not establish the property. Unknown is never a pass.

The report covers OS release metadata, systemd/runtime detection, the `systemd-analyze` version command, required service account and IPC group, reference configuration/state/runtime/executable path metadata, and AppArmor/SELinux enforcement interfaces.

A detected systemd binary without the active runtime marker is not reported as an active systemd host. A non-reference service manager is reported as unsupported until a separate adapter and acceptance suite exist. AppArmor/SELinux unknown or disabled states are not treated as verified protection.

## Safety and limitations

- Read-only: no account/group changes, filesystem creation/deletion, chmod/chown, repair, service start/stop/reload, or persistent-store access.
- Version probes invoke only the selected executable with `--version`, bounded by a three-second timeout, with no shell and no stdin.
- JSON contains status and bounded diagnostic details, not trusted configuration contents or credential material.
- `--root` supports isolated filesystem fixtures; it does not chroot and must not be treated as a sandbox.
- `verified` applies only to the property explicitly probed. It does not prove that the RP service can safely start, that systemd directives are enforced, that MAC policy permits only intended actions, or that authorization is safe.
- The existing host preflight remains the more focused check for configuration file race defenses and complete pre-start resource validation.
- Native Debian 13 VM/host acceptance remains outstanding.

Example:

```sh
python3 scripts/ops/syntrakey-deployment-capabilities.py
```

This report does not authorize privileged provisioning, service activation, authentication, approval confirmation, grant issuance, browser ingress, or side-effect dispatch.
