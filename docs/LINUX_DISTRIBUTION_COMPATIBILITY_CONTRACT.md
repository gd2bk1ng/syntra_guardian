# Linux Distribution Compatibility Contract

Status: **design contract — not an implementation or support claim**

This document defines the compatibility boundary for Syntra Guardian and the SyntraKey local service across mainstream Linux distributions. Debian 13 is the current reference deployment environment. Ubuntu, Linux Mint, Syntra OS, and other Linux distributions are intended targets, but a target is not declared supported until its required build, installation, runtime, and security tests pass.

## 1. Product requirement

The same Guardian core behavior and security invariants must be preserved across supported Linux distributions. Distribution differences belong in packaging and host-integration adapters, not in duplicated policy, authentication, evidence, or authorization logic.

"Linux distribution support" does not mean every distribution has identical packages, service managers, mandatory-access-control policy, or default filesystem layout. It means each supported installation provides the same documented product contract, or fails closed with a precise unsupported-capability result.

The initial product scope is Linux distributions on supported Linux kernels. Windows and macOS are not implied by this contract; they would require separately designed and tested platform adapters.

## 2. Architectural boundaries

### Distribution-neutral core

The Rust core, durable-store invariants, policy evaluation, evidence semantics, and authorization state machine must not depend on a distribution name, package manager, init system, desktop environment, or optional MAC framework.

Do not fork core behavior for Debian, Ubuntu, Mint, Fedora, openSUSE, Arch, or Syntra OS.

### Linux host adapter

Keep Linux-specific mechanisms behind a narrow adapter boundary, including:

- Unix-domain socket creation and permissions.
- Linux peer-credential verification (including SO_PEERCRED).
- Runtime and persistent state directory provisioning.
- Process identity and ownership checks.
- Optional AppArmor or SELinux policy integration.
- Service-manager integration and lifecycle supervision.

The adapter must report which security capabilities were detected and enforced. It must never substitute a weaker check silently when a required capability is absent.

### Distribution packaging and service integration

Package metadata, dependency names, filesystem ownership, service-manager units, and MAC profiles are deployment artifacts. They may vary by distribution, but must install the same versioned binary and configuration contract.

The current systemd unit is one deployment adapter, not proof that the service can run under every init system. OpenRC, runit, s6, or other supervisors require explicit adapters and acceptance tests before being listed as supported.

## 3. Filesystem and configuration contract

Use documented Linux filesystem conventions and keep paths centralized in the host adapter/configuration contract:

- Administrator-controlled configuration: /etc/syntra-guardian/.
- Persistent service state: /var/lib/syntra-guardian-auth/.
- Runtime sockets and transient state: /run/syntra-guardian-auth/.
- Executable installation: distribution-appropriate system executable path (for example /usr/libexec/ or /usr/lib/).
- User-owned CLI configuration and data: XDG Base Directory conventions where applicable.

These are defaults, not permission to hard-code divergent paths in security logic. Any configurable path must be validated for ownership, permissions, symlinks, and expected filesystem type before use. Runtime directories must be recreated safely at service start. Persistent state must never be moved or silently reinitialized by a package upgrade.

Package removal must preserve user data and durable security evidence unless the administrator explicitly requests a separately documented purge operation. Upgrades must not reset trust state, counters, epochs, credentials, or evidence.

## 4. Service-manager contract

A service manager is a supervisor, not an authorization authority.

Each supported service-manager adapter must preserve:

- A dedicated unprivileged service identity and narrowly scoped IPC group.
- Protected persistent state and runtime directories.
- No-new-privileges and an empty capability set where supported.
- Restricted filesystem writes and network address families.
- Deterministic startup ordering and restart behavior.
- Clean shutdown and safe restart semantics.
- The same socket ownership/mode and peer-identity checks enforced by the service itself.

Where a supervisor cannot express a hardening control, the service must enforce the corresponding invariant itself or the deployment must be marked unsupported. Documentation must distinguish service-level enforcement from supervisor-level defense in depth.

## 5. Mandatory-access-control contract

AppArmor and SELinux are optional host security integrations, not universal prerequisites for the core.

- If a supported system enforces AppArmor, provide and test a profile where practical.
- If a supported system enforces SELinux, provide and test policy/labels where practical.
- If neither is enabled, the service must still enforce its own UID/GID, socket, filesystem, and protocol boundaries.
- If a deployment policy denies a required operation, startup must fail closed and emit a bounded diagnostic that does not disclose secrets or sensitive request content.

A missing MAC framework must not be misreported as an active protection. A present but enforcing framework must not be bypassed to make installation succeed.

## 6. Compatibility tiers and evidence

A distribution may be advertised as supported only after the relevant evidence is attached to an exact source commit and package artifact.

| Tier | Meaning | Minimum evidence |
|---|---|---|
| Build-tested | Core and service compile on the distribution/toolchain | Locked build, format, tests, Clippy; recorded compiler and native dependency versions |
| Install-tested | Package/source installation and removal behave correctly | Fresh install, upgrade, uninstall, configuration/data preservation |
| Runtime-tested | Service starts and performs its documented non-authorizing IPC behavior | Native boot/service-manager test, socket ownership/mode, peer-credential checks, restart and failure tests |
| Security-tested | Host security controls preserve the required boundary | Negative UID/GID tests, path/symlink tests, MAC-enforcing tests where available, independent review |
| Supported | All required tiers pass for a named distribution release and architecture | Reproducible evidence package, exact commit/artifact hashes, known limitations and support window |

A CI container can provide build and package-lifecycle evidence. It does not prove boot, systemd/OpenRC behavior, kernel peer credentials, AppArmor/SELinux enforcement, or hardware behavior. Those require an appropriate VM or physical host.

## 7. Initial validation matrix

Use a staged matrix rather than claiming universal compatibility prematurely:

1. Debian 13 Trixie — primary reference; native external-drive Syntra OS acceptance is a separate deployment test.
2. Ubuntu LTS — primary non-Debian reference.
3. Linux Mint — test a named supported release; do not infer full compatibility solely from its Ubuntu base.
4. Fedora — validate RPM packaging and SELinux-enforcing behavior.
5. openSUSE — validate RPM packaging and its supported MAC/service defaults.
6. Arch Linux — validate rolling-release dependency and packaging behavior.

For each distribution, record exact release, architecture, kernel, libc, Rust toolchain, SQLite, OpenSSL/native crypto libraries, service manager, and MAC state. Never substitute a container result for native-host evidence.

The initial CI matrix should prioritize affordable, reproducible build and test coverage. Native service-manager and MAC acceptance should run on a smaller set of disposable VMs. Do not add paid CI dependencies.

## 8. Required acceptance tests

At minimum, the cross-distribution test suite must verify:

- Locked build and full test suite on the declared Rust compatibility lines.
- No accidental dependency on a distribution-specific path or package name in core logic.
- Fresh install, upgrade, rollback/failed-upgrade behavior, removal, and preservation of configuration and durable state.
- Correct service UID/GID, directory ownership/modes, socket ownership/modes, and peer-credential allow/deny behavior.
- Safe handling of missing, symlinked, wrongly owned, or overly permissive config/state/runtime paths.
- Service restart and crash behavior without replaying consumed authentication state or truncating evidence.
- AppArmor/SELinux enforcing behavior on applicable targets.
- No network listener or browser ingress unless a separately reviewed feature explicitly introduces one.
- The current non-authorizing boundary remains intact: no approval, grant issuance, or side-effect dispatch.

## 9. Current implementation status and limitations

- Guardian's current general CI runs on Ubuntu.
- A dedicated Debian 13 source-install lifecycle workflow exists.
- The SyntraKey RP-service draft currently contains a systemd unit, Linux Unix-socket IPC, Linux peer-credential checks, and FHS-style service paths.
- The RP service remains non-authorizing.
- The systemd unit is a deployment template; it is not native deployment evidence.
- No broad distribution support matrix has been executed.
- No claim is made here that Fedora, openSUSE, Arch, all Ubuntu/Mint releases, or every Linux distribution is already supported.

The next implementation work must extract and test the Linux host adapter contract, make deployment paths explicit and validated, and add packaging/supervisor adapters incrementally. Preserve the existing Rust 1.88 Guardian core and Rust 1.89+ isolated RP-service compatibility boundary; do not raise the core MSRV to solve packaging differences.

## 10. Change-control rule

Any change to service identity, socket permissions, peer-credential checks, filesystem paths, service hardening, or MAC policy crosses a security boundary. It requires an explicit threat-model update, positive and negative tests, exact-head CI, and review. A packaging convenience must never weaken the security contract.


## 11. Source-level adapter extraction sequence

The current RP-service source has a clear first extraction boundary. This section records the observed coupling so implementation can proceed incrementally without changing behavior or weakening the non-authorizing state.

### Current source facts

At the PR #127 source checkpoint:

- `syntrakey/rp-service/service.rs` imports Unix filesystem and Unix-domain socket APIs directly, calls Linux `SO_PEERCRED` through `nix::sys::socket::PeerCredentials`, and owns socket creation, framing, peer policy, worker limits, and request dispatch in one module.
- The same module hard-codes the root-owned configuration path `/etc/syntra-guardian/rp-service.toml` and runtime socket paths under `/run/syntra-guardian-auth/`.
- `syntrakey/rp-service/main.rs` hard-codes the durable-store path `/var/lib/syntra-guardian-auth`.
- `syntrakey/rp-service/syntrakey-rp-service.service` expresses systemd-specific identity, directory provisioning, restart, filesystem, capability, and address-family restrictions.
- The service currently starts no browser listener and exposes no authorization operation. Its IPC responses remain explicitly non-authorizing.

These are Linux/FHS/systemd implementation choices, not distribution-neutral core behavior. The systemd unit and current paths are valid reference defaults, not a portable abstraction by themselves.

### Incremental extraction plan

1. **Freeze the existing security behavior.** Preserve current positive and negative tests for config ownership, symlink rejection, socket parent protection, socket mode, peer UID allow/deny, bounded frames/workers, and non-authorizing protocol responses. Add no new privilege or network surface.
2. **Centralize deployment paths without making them permissive.** Introduce a small typed host-path configuration with the current FHS paths as defaults. Validate absolute normalized paths, parent ownership, file type, symlink status, permissions, and persistent-state identity before opening or binding. Reject unsafe overrides; never silently fall back to a different directory.
3. **Separate Linux IPC mechanics from protocol policy.** Keep the versioned request/response schema and non-authorizing dispatch independent from the Linux socket/peer-credential implementation. The first adapter remains Linux Unix sockets plus kernel peer credentials; do not add a fake portable fallback.
4. **Keep service supervision outside the binary's trust decisions.** Retain systemd as the first deployment adapter. Add another supervisor only with equivalent identity, directory, restart, shutdown, and hardening acceptance tests. A service manager must not become an authorization authority.
5. **Add native-host evidence before support claims.** Test Debian 13 first, then one Ubuntu LTS release, followed by named Mint/Fedora/openSUSE/Arch releases. Record service manager and MAC state. Use disposable native VMs for service and MAC tests; containers are insufficient evidence.
6. **Re-audit the non-authorizing boundary after each slice.** No browser ingress, registration/assertion ingress, approval confirmation, grant issuance, or side-effect dispatch is introduced by adapter extraction.

### Change-control gates

Each implementation slice must be independently reviewable and reversible. Preserve Rust 1.88 Guardian core and Rust 1.89+ RP-service toolchain boundaries. Require exact-head formatting, locked build, tests, strict Clippy, CodeQL, and license-policy checks. Any change to peer identity, path validation, socket ownership/mode, or service hardening requires explicit negative tests and security review. Do not merge stacked work out of order; this plan does not authorize production activation or merging.
