# SyntraKey Privileged Provisioner Design

Status: **design only — no privileged provisioner or mutation path is implemented**

This document specifies the next host-provisioning boundary after the read-only preflight and deployment-capability report. It is deliberately narrower than a general-purpose Linux installer. Version 1 is a Linux host provisioner for the existing SyntraKey RP-service reference deployment. It must not change the authorization model, protocol, cryptographic verification, durable-store semantics, or service runtime behavior.

The existing systemd unit remains unchanged. The provisioner is a separate, explicitly invoked installation/deployment operation; it is never embedded in the long-running RP-service process.

## 1. Goals and non-goals

### Goals

- Prepare only the documented service identity, IPC group, trusted configuration location, persistent-state directory, runtime-directory policy, executable location, and selected supervisor artifact. Install trusted configuration only from an explicit administrator-supplied input and only when the destination is absent.
- Make every proposed change inspectable before privileged application.
- Reject identity collisions, unsafe filesystem objects, unsupported host capabilities, ambiguous state, and stale plans.
- Preserve all pre-existing durable state and administrator-controlled configuration by default.
- Be safe to interrupt and safe to rerun after partial completion.
- Produce a bounded, machine-readable result that distinguishes verified preconditions, completed actions, skipped actions, and failures.
- Keep distribution-specific identity and supervisor operations behind explicit Linux host adapters.

### Non-goals

Version 1 does not:

- Enable authentication, approval confirmation, grant issuance, authorization, browser ingress, or side-effect dispatch.
- Create or enroll agent/approval client identities, choose their UIDs, or silently edit trusted client policy.
- Initialize, migrate, reset, repair, compact, prune, or inspect the contents of the durable authentication database.
- Rotate keys, epochs, counters, credentials, or trust state.
- Install packages or download binaries, contact a network, invoke a shell, or execute commands supplied by a plan.
- Disable, weaken, or replace AppArmor, SELinux, kernel protections, or an existing service manager.
- Remove users, groups, files, directories, packages, services, or persistent data.
- Claim support for a distribution or supervisor without its own native acceptance evidence.

## 2. Trust boundaries and execution model

There are three separate components:

1. **Read-only planner:** collects the current host facts, evaluates preconditions, and emits a versioned plan. Planning must not require root and must not mutate the host.
2. **Privileged applier (future implementation):** accepts only a plan produced by the supported planner, validates its schema and digest, re-reads all relevant host facts, and applies the fixed operation set. It must require effective UID 0 and an explicit operator approval of the exact plan digest.
3. **RP-service:** remains responsible for validating trusted configuration and filesystem assumptions, opening and verifying durable state, creating sockets, obtaining kernel peer credentials, and enforcing channel-specific UID policy. Provisioning success never substitutes for these runtime checks.

The planner and applier must be separate commands or clearly separated execution modes. The RP-service must not invoke either component, acquire privilege, repair its environment, or self-provision.

The applier must not accept arbitrary shell commands, executable paths, package-manager arguments, service names, ownership targets, or filesystem paths from plan input. A plan describes a fixed set of typed operations; the implementation maps those operation identifiers to compiled-in adapter functions and fixed reference paths.

## 3. Version-one immutable reference contract

The first implementation must use the paths and identities already defined by the host-provisioning contract:

| Resource | Version-one reference |
|---|---|
| Service account | `syntra-guardian-auth`, dedicated, non-root, no interactive login |
| IPC group | `syntra-guardian-ipc` |
| Trusted configuration | `/etc/syntra-guardian/rp-service.toml`, administrator-controlled, root-owned |
| Persistent state | `/var/lib/syntra-guardian-auth`, service-owned, mode `0700` |
| Runtime directory | `/run/syntra-guardian-auth`, service-owned, mode `2750` |
| Service executable | `/usr/libexec/syntra-guardian/syntrakey-rp-service` |
| Reference supervisor | Existing systemd unit and its current hardening settings |

The agent and approval client UIDs remain explicit trusted configuration inputs. They must be distinct, nonzero, and different from the service UID. The provisioner must not guess them, assign them, add arbitrary users to the IPC group, or weaken the independent `SO_PEERCRED` checks.

Version one must reject custom paths and alternate supervisors rather than accepting partially understood configurations. Future adapters require separate design and acceptance evidence.

### Client identity and IPC reachability preconditions

The numeric client UIDs in the trusted RP-service configuration are not sufficient by themselves to establish a usable or safe local IPC deployment. The service creates its sockets beneath `/run/syntra-guardian-auth`, whose reference directory is owned by the service account and IPC group with mode `2750`; the sockets are created with mode `0660` and the service's primary group is `syntra-guardian-ipc`. A client that lacks directory traversal or socket group access cannot connect, regardless of the later `SO_PEERCRED` UID check.

Before a plan can be applicable, the read-only planner must verify both configured client principals independently:

- The configured non-root UID resolves to exactly one local account through the host's authoritative account lookup.
- The operator supplies the expected local account name for that UID in the plan input. The lookup must confirm the exact name-to-UID mapping; the planner must not infer which human or process should receive access.
- The resolved UID is distinct from the service UID and from the other client UID.
- The account's effective primary and supplementary group list includes the exact `syntra-guardian-ipc` GID, so it can traverse the protected runtime directory and connect to the `0660` sockets.
- The account/group lookup completes without ambiguity, NSS failure, truncation, or an unsupported identity source. Unknown results are blockers, not passes.
- The resulting plan binds the expected account names, numeric UIDs, IPC group name/GID, and lookup status to its canonical digest. The applier must repeat the lookups and membership checks immediately before any operation; a changed mapping invalidates the plan.

Version one does **not** create client accounts, select their UIDs, enroll arbitrary users, or change group membership. If either client is absent, maps to a different account, or lacks the required IPC-group membership, the planner must emit a blocker and propose no applicable provisioning sequence. The operator may arrange a narrowly scoped account/group change through the host's separately approved administration process, then generate a new plan. The provisioner must not repair the mismatch automatically.

These filesystem permissions are an additional reachability gate, not an authorization decision. Membership in the IPC group only permits attempting a connection. The RP service must continue to enforce the exact channel-specific UID through `SO_PEERCRED`; a group member whose UID is not configured for that channel must be denied. The agent and approval principals must remain distinct.

The read-only preflight must include positive and negative cases for: correct account-name/UID mapping and supplementary membership; absent account; name/UID mismatch; duplicate or ambiguous account lookup; absent IPC group; missing supplementary membership; primary-group membership; lookup/NSS failure; duplicate client UIDs; a client UID equal to the service UID; and a UID mapped to an unexpected account. Tests must prove that planning makes no changes to passwd, group, shadow, gshadow, or account-management state.

## 4. Plan format and lifecycle

The plan is a versioned JSON document. The exact schema must be committed and tested before an applier is implemented. At minimum it contains:

- `schema_version` and a fixed `provisioner_id` / implementation version.
- A unique plan identifier and creation timestamp for audit correlation only; timestamps are not trusted authorization evidence.
- Target distribution and architecture metadata, plus the selected host-adapter identifier.
- A read-only preflight summary with each required capability marked `verified`, `unsupported`, or `unknown`.
- The immutable reference contract identifier.
- A list of typed operations, each with a stable operation ID, target resource, expected pre-state, intended post-state, and whether it is create-only or validate-only.
- Explicit preconditions and blockers.
- A canonical plan digest computed over the defined canonical representation, excluding the digest field itself.

The schema must reject unknown fields, duplicate keys, duplicate operation IDs, unsupported schema versions, non-canonical or out-of-scope paths, invalid numeric identities, and operations not in the versioned allowlist. Booleans must not be accepted where integers are required. Parsing must be bounded by a documented maximum input size and nesting depth.

The lifecycle is:

1. **Inspect:** run the existing read-only host preflight and capability report; collect additional facts needed by the proposed operation set.
2. **Plan:** generate a deterministic plan from those facts and the fixed reference contract. No changes occur.
3. **Review:** display the exact operations, preconditions, preserved resources, blockers, and plan digest. A human reviews the plan outside the applier.
4. **Approve:** the operator explicitly supplies the exact displayed digest to the privileged applier. A generic yes/no flag without digest binding is insufficient.
5. **Revalidate:** the applier re-reads every relevant object and capability. Any changed precondition invalidates the plan; the applier must stop and require a new plan.
6. **Apply:** execute only the allowlisted operations, in dependency order, with bounded per-operation results.
7. **Verify:** independently inspect the resulting resource type, owner, group, mode, identity attributes, supervisor artifact, and service state boundary.
8. **Report:** emit a final structured report containing the plan digest, operations attempted/completed/skipped, failures, and verification results. Never include secrets or configuration contents.

The plan digest binds the operator's approval to the reviewed proposal. It is not a signature, trusted timestamp, independent authorization factor, or proof that the host is trustworthy.

## 5. Operation allowlist

The initial allowlist is intentionally small:

| Operation ID | Permitted behavior | Required safeguards |
|---|---|---|
| `identity.ensure_service_account` | Create the dedicated service account only when absent | Reject existing UID/name collisions; fixed non-login attributes; verify after creation |
| `identity.ensure_ipc_group` | Create the dedicated IPC group only when absent | Reject conflicting name/GID; do not add arbitrary members |
| `directory.ensure_config_parent` | Create the fixed configuration parent only when absent | Verify every ancestor; no symlinks; root ownership and restrictive mode |
| `file.install_trusted_config` | Install an explicitly supplied, validated configuration only when the fixed destination is absent | Bind source bytes to the plan digest; validate exact schema and distinct non-root client UIDs; never overwrite an existing file |
| `directory.ensure_state` | Create the fixed state directory only when absent | Never replace or recursively modify an existing directory; preserve all contents |
| `directory.ensure_runtime_policy` | Configure the fixed runtime directory through the selected supported supervisor | Do not manually delete stale paths or sockets; verify runtime recreation behavior |
| `file.install_service_executable` | Install a separately supplied, verified build artifact at the fixed path | Verify artifact digest and provenance input; fixed owner/group/mode; atomic same-filesystem installation |
| `supervisor.install_reference_unit` | Install the reviewed systemd unit artifact only when its expected state permits | Refuse conflicting modified units; preserve local changes; no enable/start/restart in v1 |
| `resource.verify` | Recheck a named resource without changing it | Read-only and bounded |

The table defines a proposed future contract, not implemented behavior. Each operation needs a precise adapter specification and negative tests before code is written.

No generic `delete`, `replace`, `recursive_chown`, `chmod_tree`, `reset_state`, `repair`, `enable_service`, `start_service`, `restart_service`, `run_command`, or `execute_hook` operation may exist in the plan schema.

## 6. Collision and filesystem safety

The applier must fail closed when it encounters:

- An existing account or group with an unexpected UID, GID, primary group, shell, home, or other security-relevant attributes.
- A requested UID/GID already assigned to an unrelated identity.
- Symlinks, hard-link surprises, mount-point ambiguity, unexpected file types, unsafe ownership, permissive modes, or non-directory path ancestors.
- A configuration file that differs from the expected administrator-controlled state.
- An existing supervisor unit that has local modifications or cannot be matched to a known managed artifact.
- An existing persistent-state directory whose ownership, mode, type, or provenance is ambiguous.
- An unsupported or unknown mandatory host capability.
- A host distribution, architecture, or supervisor outside the explicit tested matrix.

Filesystem operations must be resistant to time-of-check/time-of-use races. The implementation design must use directory file descriptors and no-follow resolution (for example, Linux `openat2` constraints where available, with a separately reviewed safe fallback) rather than trusting a prior pathname check. It must not follow symlinks during creation, installation, or verification. Temporary files must be created in the destination filesystem with restrictive permissions and atomically renamed only after validation.

The exact fallback for kernels lacking the preferred safe path-resolution primitive must be specified and tested; if equivalent safety cannot be established, provisioning is unsupported on that host. Do not silently fall back to ordinary path-based recursive operations.

## 7. Persistent-state preservation

The durable store is the highest-risk resource in this operation set.

- If the state directory is absent, the provisioner may create an empty directory with the fixed owner and mode.
- If it exists, the provisioner may validate it but must not recursively change ownership or permissions, replace it, initialize a database, migrate a schema, delete files, truncate evidence, or rewrite database/WAL/SHM files.
- If existing contents or metadata do not satisfy the contract, report a blocker. Do not repair automatically.
- Existing configuration, credentials, trust files, counters/epochs, and evidence must remain byte-for-byte unchanged.
- No rollback path may delete or restore over persistent state.

A future migration or recovery utility requires its own design, backup/restore proof, explicit operator approval, and independent acceptance tests. It is not part of provisioning.

## 8. Failure, interruption, idempotence, and recovery

Provisioning is not an atomic transaction across Linux identity databases, filesystems, and service-manager resources. The implementation must not claim all-or-nothing semantics.

Each operation must have a bounded state transition and a durable or reconstructible completion record that does not contain secrets. After interruption, a rerun must inspect actual host state rather than trusting a stale progress marker.

Recovery rules:

- A resource created by the current invocation may be retained if it is safe and matches the intended post-state; a later run validates and continues.
- A partially written executable or trusted-configuration artifact must not become visible at the final path. Use temporary same-filesystem files, fsync where required, verify, then atomic rename. The trusted configuration source is an explicit administrator-supplied input; its bytes and strict schema are checked against the plan before installation. An existing destination is never overwritten.
- If a newly created account/group or directory cannot be safely completed, report the partial state. Do not automatically delete it; cleanup is a separate explicitly reviewed operation.
- Existing resources are never removed or replaced to make a rerun succeed.
- A changed precondition, uncertain ownership, interrupted atomic installation, or ambiguous result stops the sequence.
- The service remains stopped/disabled unless an operator separately performs the documented service activation procedure after acceptance. Version one does not start, enable, reload, or restart the service.

Idempotence means repeated execution converges only across explicitly recognized safe states. It does not mean forcing arbitrary host state into compliance.

## 9. Privilege and approval safeguards

- Planning is read-only and should run without root.
- Applying requires effective UID 0, an interactive local operator context, and explicit approval bound to the displayed plan digest.
- No remote/network-triggered apply mode.
- No ambient privilege escalation, setuid helper, daemon API, browser UI, or service self-repair.
- No shell invocation and no plan-supplied executable or argument vector.
- Any fixed external helper used by a distribution adapter must be an absolute, trusted, root-owned executable with safe parent directories, fixed arguments, bounded timeout/output, and explicit exit-status handling. Prefer native APIs where practical.
- The applier must reject execution from an untrusted working directory or with unsafe environment variables affecting module loading, configuration lookup, or executable resolution.
- Logs and reports must redact secret material and bound diagnostic length.
- Approval of a plan does not authorize service activation, authentication, approval, grants, or side-effect dispatch.

## 10. MAC and supervisor behavior

The provisioner must preserve the host's current AppArmor/SELinux enforcement state. It may install a reviewed SyntraKey-specific policy only in a later, separately specified operation after policy content and expected access are independently reviewed.

It must never disable enforcement, unload profiles, set SELinux permissive, change global policy, or label broad filesystem trees as a shortcut. If the expected policy cannot be installed without weakening existing policy, the result is unsupported and provisioning stops.

Version one recognizes only the existing systemd reference artifact. It must not enable or start the unit. Unit installation must preserve local modifications by refusing conflicts rather than overwriting them. Native tests must verify effective systemd sandboxing and runtime behavior; a successful unit parser is not sufficient.

## 11. Verification and evidence package

A future implementation must provide:

- Unit tests for strict plan parsing, canonical digest stability, duplicate/unknown-field rejection, invalid operation rejection, and deterministic planning.
- Adapter tests for identity collisions, symlink/hard-link/path traversal attacks, wrong ownership/modes, unexpected file types, mount/path races, and unsafe environment.
- Fault-injection tests at every operation boundary, including process termination between temporary-file creation, fsync, rename, and verification.
- Idempotence tests across fresh, already-correct, partially-created, conflicting, and ambiguous host states.
- Preservation tests proving existing state/configuration bytes and metadata are unchanged.
- Tests proving that no delete/reset/recursive repair/service activation/network action can be expressed or executed.
- Disposable native Debian 13 VM acceptance for identity creation, systemd artifact handling, directory ownership/modes, runtime recreation, service start/stop only in a separate activation test, socket permissions, and peer UID behavior.
- Native AppArmor/SELinux evidence for each claimed policy integration.
- A machine-readable evidence manifest with host image/version, tool versions, plan schema version, plan digest, test results, and explicit limitations.

CI in an unprivileged container may test pure logic and fixtures. It cannot by itself prove real account databases, mount behavior, kernel path-resolution guarantees, systemd runtime behavior, or MAC enforcement.

## 12. Implementation gates and sequence

No privileged implementation begins until all of the following are complete:

1. This design is reviewed and merged only after the full PR stack is independently assessed in dependency order.
2. The plan JSON schema and canonicalization rules are specified in a separate testable artifact.
3. The exact allowlisted operation contracts and distro adapter boundary are reviewed.
4. The filesystem race-resistance strategy and kernel fallback policy are proven by focused tests.
5. The state-preservation and interrupted-operation recovery matrix is reviewed.
6. A threat model covers malicious local users, hostile environment variables, path races, identity collisions, modified supervisor artifacts, and compromised planner output.
7. An independent security review approves the implementation plan.

After those gates, proceed in small, separately reviewable slices: schema/parser only; deterministic read-only planner; plan display and digest-bound approval; one create-only identity operation; fixed directory creation; artifact installation; supervisor artifact validation; then native acceptance. Each slice requires exact-head CI and review. Service activation remains a separate future gate.

## 13. Current implementation status

| Capability | Status |
|---|---|
| Read-only host preflight | Implemented; exact-head CI evidence tracked in its PR |
| Read-only deployment capability report | Implemented; report does not establish deployment readiness |
| Host provisioning contract | Documentation only |
| Privileged plan schema | Not implemented |
| Deterministic plan generator | Not implemented |
| Digest-bound approval flow | Not implemented |
| Privileged applier | Not implemented |
| Identity/directory/artifact mutation | Not implemented |
| Service activation through provisioner | Explicitly out of scope |
| Production authorization or dispatch | Not implemented / remains blocked by separate security gates |

This document is a design boundary, not an authorization to mutate a host. The external-drive Syntra OS installation and the current development host remain separate environments; no provisioning action against either is implied.
