# SyntraKey Linux Host Provisioning Contract

Status: **design contract — no additional service-manager adapter is implemented**

This contract separates privileged host provisioning from service supervision and from the SyntraKey process. It is the next incremental boundary after the Linux IPC transport extraction.

## 1. Responsibilities

Three distinct responsibilities must remain separate:

1. **Host provisioning** prepares trusted operating-system resources: service identity, IPC group, client identities/group membership as explicitly configured, configuration directory and file, persistent state directory, runtime directory policy, executable ownership/mode, and any host MAC policy.
2. **Service supervision** starts, stops, restarts, and monitors the process. systemd is the current reference supervisor. A supervisor does not decide who is authorized to use an IPC channel.
3. **The RP-service process** validates its trusted configuration and filesystem assumptions, opens and verifies durable state, creates its own sockets, obtains kernel peer credentials, and enforces the configured UID policy. These checks remain mandatory even when the host provisioner or supervisor claims to have prepared resources correctly.

No supervisor or provisioning script may bypass the checks performed by the process.

## 2. Reference identities and resources

The current systemd template establishes the following reference contract:

| Resource | Reference requirement |
|---|---|
| Service account | Dedicated unprivileged `syntra-guardian-auth` identity |
| IPC group | Dedicated `syntra-guardian-ipc` group |
| Trusted configuration | Root-owned `/etc/syntra-guardian/rp-service.toml`; parent not group/world writable; file regular, single-link, bounded, and not group/world writable |
| Persistent state | `/var/lib/syntra-guardian-auth`; service-owned and mode `0700` |
| Runtime directory | `/run/syntra-guardian-auth`; service-owned and protected against group/world writes |
| IPC sockets | Created by the service; mode `0660`; kernel peer UID is checked per channel |
| Executable | `/usr/libexec/syntra-guardian/syntrakey-rp-service` in the current systemd template |

The agent and approval client UIDs are separately configured in the root-owned service configuration. They must be distinct, non-root, and different from the service UID. Socket group access is not an authorization decision: the process independently checks `SO_PEERCRED` UID against the channel-specific configured UID.

The service currently validates path shape and performs resource-specific checks when opening configuration, durable state, and binding sockets. The typed deployment-path object does not itself prove ownership, type, permissions, or symlink safety for every path. Do not treat path construction as filesystem validation.

## 3. Provisioning contract

A future provisioner must be an explicit privileged installation/deployment operation, not a privileged code path added to the long-running RP-service process.

It must:

- Create the dedicated service account and IPC group idempotently, without assigning interactive login access.
- Reject identity collisions and refuse to repurpose an unrelated existing account or group.
- Create administrator-controlled configuration with restrictive ownership and permissions.
- Create or validate the persistent state directory without replacing, deleting, resetting, or recursively changing existing durable data.
- Define runtime-directory creation and cleanup through the selected supervisor or a narrowly scoped host mechanism. Runtime state must be recreated safely after reboot.
- Install the executable and supervisor artifact with explicit owner, group, and mode.
- Apply supported AppArmor/SELinux policy without disabling enforcing host policy.
- Report the exact operations performed and fail with bounded diagnostics when a required invariant cannot be established.
- Be idempotent and safe to rerun after partial failure.
- Never silently fall back to a different path, identity, permission, service manager, or weaker security capability.

Provisioning must distinguish a newly created empty state directory from an existing durable store. Existing data is preserved by default. Any future migration or purge must be a separately designed, explicit, reviewable operation with backup/recovery semantics.

## 4. Supervisor adapter contract

A supervisor adapter is responsible only for lifecycle and resource preparation that the platform's service manager is designed to own.

Every supported adapter must preserve:

- Dedicated unprivileged service identity and IPC group.
- Persistent state ownership/mode and preservation across restart/upgrade.
- Protected runtime directory and safe recreation.
- Start ordering after required local filesystem resources are available.
- Deterministic stop and restart behavior.
- No-new-privileges and capability restrictions where supported.
- Filesystem and address-family restrictions where supported.
- The same executable arguments and trusted configuration contract.
- Service-level socket mode and peer-UID checks; supervisor controls are defense in depth, not substitutes.

If a supervisor cannot express a required control, either enforce the invariant in the service or provisioning layer and prove it with tests, or mark that deployment unsupported. Never silently weaken the contract to make a service start.

## 5. systemd reference behavior

The existing `syntrakey-rp-service.service` remains the first reference supervisor. Its `User`, `Group`, `RuntimeDirectory`, `StateDirectory`, directory modes, `NoNewPrivileges`, capability restrictions, filesystem protections, and `RestrictAddressFamilies=AF_UNIX` are security-relevant.

This document does not replace that unit, alter its settings, or claim that a separate privileged provisioning utility exists. Debian 13 CI currently verifies the unit and source-level contract in an isolated Trixie container. That check does not prove a native boot, actual account lifecycle, socket operation under systemd, or AppArmor/SELinux enforcement on a physical host or VM.

## 6. Acceptance evidence for a future adapter

Before declaring another supervisor supported, add disposable native-host or VM acceptance tests for:

1. Fresh provisioning creates only the intended service account, group, directories, config, and supervisor artifact.
2. Repeated provisioning is idempotent and does not alter existing durable-state contents.
3. Unsafe pre-existing account/group collisions, symlinks, wrong owners, unexpected file types, and permissive modes fail closed.
4. Upgrade and failed-upgrade paths preserve config, credentials, trust state, counters/epochs, and evidence.
5. Reboot/runtime-directory recreation does not expose stale sockets or unsafe paths.
6. Start, stop, restart, crash, and shutdown behavior preserve the non-authorizing boundary.
7. Socket mode remains `0660`; wrong peer UIDs are denied independently on agent and approval channels.
8. MAC-enforcing configurations remain enforcing and permit only the documented operations.
9. No browser listener, network ingress, approval confirmation, grant issuance, or side-effect dispatch appears.

A container-based unit parser or source assertion is useful CI evidence, but is not a substitute for native service-manager, kernel, filesystem, or MAC testing.

## 7. Implementation sequence

Proceed in reversible slices:

1. Keep the current systemd unit and runtime behavior unchanged while documenting and testing the provisioning contract.
2. Add a non-mutating host preflight that reports required identities, paths, permissions, and supervisor capabilities without creating or changing them.
3. Design an explicit privileged provisioner with dry-run/plan output, collision detection, and preservation guarantees before enabling mutation.
4. Extract a supervisor-neutral deployment description from which the systemd artifact can be validated or rendered without duplicating security policy.
5. Add another supervisor only after its provisioning and native acceptance evidence meet this contract.

Each slice requires exact-head CI, positive and negative tests, and review. No implementation step in this plan authorizes production authentication, approval, grant issuance, or dispatch. Keep the Rust 1.88 Guardian core and Rust 1.89+ RP-service toolchain boundary unchanged.
