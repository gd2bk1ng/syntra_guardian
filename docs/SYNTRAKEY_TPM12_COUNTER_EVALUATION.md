# TPM 1.2 Monotonic-Counter Evaluation

**Status: READ-ONLY HARDWARE CAPABILITY VERIFIED; EXACT DEBIAN TRIXIE `tcsd` COUNTER-DISPATCH CODE VERIFIED BY MATCHING BUILD ID; STATIC AUTH-SESSION MAPPING/RESTORE PATH PARTIALLY VERIFIED; EFFECTIVE OWNER-AUTHORIZATION AND LOCAL CALLER ISOLATION UNVERIFIED; COUNTER-ONLY BACKEND REJECTED; COMPOUND BACKEND UNSELECTED.**
**Checkpoint:** 2026-12-30 (America/Toronto).
**Host scope:** the separate Debian 13 Trixie Syntra OS test installation on hostname `syntra`. This is not the active fanless development host.

This document records the TPM 1.2 counter semantics that matter to SyntraKey's external rollback-anchor protocol. It does not authorize counter creation, increment, release, TPM ownership changes, NV provisioning, or direct TPM transport access.

## 1. Verified hardware observation

A bounded, read-only TrouSerS probe ran against the test host's physical TPM 1.2. The extracted Debian packages were staged but not installed; no package maintainer scripts ran. The extracted `tcsd` ran as unprivileged `tss` in a private network namespace with loopback only and a temporary persistent-store directory.

Observed result:

| TSS property | Value | Interpretation |
|---|---:|---|
| `TSS_TPMCAP_PROP_COUNTERS` | `3` | Number of available monotonic counters at query time; this property may vary. |
| `TSS_TPMCAP_PROP_MAXCOUNTERS` | `4` | Maximum number of counters supported by `TPM_CreateCounter`. |
| `TSS_TPMCAP_PROP_ACTIVECOUNTER` | `54285744` (`0x033C55B0`) | Current counter ID, not the counter value; non-sentinel. |
| `TSS_TPMCAP_PROP_MINCOUNTERINCTIME` | `0` tenths of a second | Reported minimum interval; not an unlimited-throughput or durability guarantee. |

The probe exited `0`. TrouSerS reported that the ioctl path was unavailable, fell back to read/write device support, and reached `TCSD ... up and running`. The daemon then stopped. No counter create/increment/release, NV define/read/write/release, TPM clear, or ownership change occurred.

The active ID's origin and authorization owner are unknown. The query does not identify which program selected it. **Do not use, increment, or release this counter.** The read-only values establish capability properties only.

### 1.1 Test-host identity and TPM manufacturer evidence

The same test host's complete user-provided SMBIOS inventory identifies a Lenovo ThinkPad T440p, machine type 20AN0069US, with an Intel Core i5-4200M. It reports one installed 4 GB DDR3-1600 SODIMM, a vacant second memory slot, and a 16 GB SMBIOS maximum. The system BIOS is Lenovo GLETA1WW (2.55), dated 2020-04-20.

- SMBIOS version 2.7 was reported. No standard SMBIOS Type 43 (TPM Device) structure appeared in the complete output supplied for this test host.
- Lenovo OEM SMBIOS Type 134, handle `0x0030`, was present. Its reported formatted bytes were `86 10 30 00 00 53 54 4D 20 01 01 00 00 03 01 02`, with strings `TPM INFO` and `System Reserved`.
- OpenDMI's reverse-engineered Lenovo Type 134 layout places the four-byte TCG TPM vendor ID at offset `0x05`. The bytes at that offset are `STM `, identifying STMicroelectronics as the reported TPM manufacturer. This OEM record does **not** identify an exact TPM part number or silicon revision.
- The BIOS field `Firmware Revision 1.12` is system/BIOS information; it is **not** a verified TPM firmware version. The exact TPM model, silicon revision, and TPM firmware remain **UNVERIFIED**.
- The generic SMBIOS Type 10 wording `IBM Embedded Security hardware` is not used to infer the TPM vendor or model.

No serial number, system UUID, memory serial, or other unique machine identifier is recorded here.

### 1.2 Extracted Debian TSS header inspection

The Debian TrouSerS packages were downloaded and extracted into the temporary staging directory; they were not installed. The first header search was incomplete because it searched for the specification's `Tspi_TPM_ReadCurrentCounter` spelling but did not search for TrouSerS's actual `Tspi_TPM_ReadCounter` symbol. The subsequent exact searches established the following package-header surface:

- `usr/include/tss/tspi.h:560` declares `TSPICALL Tspi_TPM_ReadCounter`. It does not declare `Tspi_TPM_ReadCurrentCounter`, `Tspi_TPM_CreateCounter`, or `Tspi_TPM_IncrementCounter`.
- `usr/include/tss/tcs.h:903-937` declares the TCS functions `Tcsip_ReadCounter`, `Tcsip_CreateCounter`, `Tcsip_IncrementCounter`, `Tcsip_ReleaseCounter`, and `Tcsip_ReleaseCounterOwner`.
- A read-only `nm -D --defined-only` inspection of the staged `libtspi.so` found the exported `Tspi_TPM_ReadCounter` symbol and lower-level `RPC_*Counter` / `Transport_ReadCounter` symbols. The RPC/transport symbols are not themselves proof of public TSP entry points.

The naming difference is material: the TCG TSS 1.2 specification calls its TSP read function `Tspi_TPM_ReadCurrentCounter` (Section 4.3.4.23.1), while this staged TrouSerS header/library exposes `Tspi_TPM_ReadCounter`. The package-specific name is what a program built against these headers must inspect and link against; do not silently treat the two spellings as identical ABI names.

The five `Tcsip_*` declarations are TCS-level TPM-call functions, not TSP wrappers. The TCG naming rules distinguish `Tcsi` functions, which do **not** result in a TPM call, from `Tcsip` functions, which **do** result in a TPM call (Section 2.1). The architecture separately identifies the TCS TPM Parameter Block Generator (`TcsipBG`) as the TCS component that converts function parameters into the byte stream sent to the TPM (Section 1.9.2.5). The monotonic-counter operations are specified in Section 5.8.2.14, and each has both a C definition and an IDL definition. They are therefore specified TCS service operations, not merely implementation-private symbols; they remain distinct from the TSP-facing `Tspi_*` API and from non-TPM-call `Tcsi_*` functions.

The TCS is a shared platform service: the specification requires that any service provider be allowed to connect and obtain TCS services, requires one TCS per platform operating system, and requires the TCS to provide single-threaded access to the TPM (Sections 1.9.2 and 1.9.2.1). Section 5.8.2.14 explicitly warns that counter creation, increment, and release must be restricted to use authorized by the platform owner, while noting that the method of enforcing this restriction varies by operating system. The TSS command-filtering section (1.9.5) describes implementation policy for allowed commands. Debian Trixie's packaged `tcsd(8)` manual page (source package `trousers 0.3.15-0.4`) states that localhost connections allow any TCS ordinals by default. Its packaged `tcsd.conf(5)` page describes `remote_ops` as the allowlist for non-local TSP hosts and says remote access defaults to denied. Therefore, an unset `remote_ops` setting is **not** a local application access-control boundary and must not be described as restricting local counter callers. The daemon's socket access still needs OS/service-level control. The pinned upstream `tcsd_ops.h` remote-operation groups do not list the counter commands; this is remote-policy context, not proof of local restrictions.

In pinned upstream TrouSerS source, the RPC wrapper declarations in `rpc_tcstp_tcs.h` put counter handlers under `#ifdef TSS_BUILD_COUNTER`; when that build option is absent, the wrappers resolve to error stubs. The exact Debian Trixie binary question is now resolved by the Build-ID-matched debug-symbol inspection recorded in Section 1.3: the staged `tcsd` binary contains all five counter RPC handler functions and all five corresponding internal TCS implementations. This verifies that counter-dispatch code is compiled into this exact Debian package; the Debian compiler flag itself was not separately recovered. The TCS interface's statement that each operation is intended to be atomic appears in an informative comment; it is a design intention, not a guarantee of a multi-operation transaction. If TCS runs as a system service, the specification prohibits transferring raw authentication data directly from a service provider to TCS; the relevant authorization and transport/session design must be respected.

This provides a standard platform-wide TPM command serialization point, but **not** a SyntraKey-exclusive writer or a transaction spanning a counter call, local-store commit, and checkpoint finalization. Shared service-provider access means TCS serialization alone does not establish SyntraKey ownership or policy isolation. The staged headers prove the `Tcsip_*` declarations exist, the TCG specification defines C/IDL TCS operations, and the Build-ID-matched debug symbols verify that the exact Debian `tcsd` binary contains the counter RPC handlers and internal implementations. They do not prove that the daemon is running, that the local service/RPC path makes these handlers reachable to a given caller, or that an appropriate command filter and protected authorization/session policy is effective. Runtime reachability and access-control details remain **UNVERIFIED**; no counter function was called.

All checks above read extracted files or ELF symbol tables only. No TPM connection, counter operation, NV operation, ownership change, or key operation occurred.

## 1.3 Exact Debian Trixie `tcsd` counter-dispatch binary verification

The staged Debian package metadata identified `trousers 0.3.15-0.4` for amd64. The extracted `/usr/sbin/tcsd` was a stripped ELF executable with GNU Build ID `60dec3db42606ec86726c707d952b274ef50ad75`. A separately downloaded `trousers-dbg 0.3.15-0.4` amd64 package contained the debug file at `usr/lib/debug/.build-id/60/dec3db42606ec86726c707d952b274ef50ad75.debug`; its GNU Build ID matched the staged daemon exactly.

Read-only symbol-table inspection of that exact Build-ID-matched debug file found all five counter RPC handlers and their corresponding internal TCS implementations:

| TCS counter operation | RPC handler in the exact Debian `tcsd` binary | Internal TCS implementation |
|---|---|---|
| Read | `tcs_wrap_ReadCounter` | `TCSP_ReadCounter_Internal` |
| Create | `tcs_wrap_CreateCounter` | `TCSP_CreateCounter_Internal` |
| Increment | `tcs_wrap_IncrementCounter` | `TCSP_IncrementCounter_Internal` |
| Release | `tcs_wrap_ReleaseCounter` | `TCSP_ReleaseCounter_Internal` |
| Release owner | `tcs_wrap_ReleaseCounterOwner` | `TCSP_ReleaseCounterOwner_Internal` |

The functions appear as nonzero-sized text symbols in the matching debug symbol table. This resolves the earlier question about whether the exact Debian Trixie daemon package contains the counter dispatch code: **the code is compiled into this exact packaged binary**. The upstream `TSS_BUILD_COUNTER` conditional explains why build inclusion needed checking, but the Debian compiler flag itself was not independently recovered; the exact binary's matched symbols are the direct evidence.

This is static code-inclusion evidence only; the separately inspected auth-session path is recorded in Section 1.4. It does not prove that a daemon is currently running, that local callers can reach a particular RPC path, that the daemon's effective configuration permits a call, or that command filtering, effective owner authorization, caller isolation, and transport protection are correct. The debug package was only downloaded and extracted; no package was installed, no daemon was started during this symbol inspection, and no TSS counter function or TPM command was invoked.

## 1.4 Exact Debian Trixie counter authorization/session path — static disassembly

The matching debug package and original stripped daemon were retained under the test user's home-directory cache so the analysis did not depend on an ephemeral `/tmp` directory. The original `tcsd` and debug file both report GNU Build ID `60dec3db42606ec86726c707d952b274ef50ad75`; all disassembly below was taken from that exact matched executable. No daemon was started.

The symbol/source mappings identify:

- `auth_mgr_check` at `0x000000000000d570`, mapped by DWARF to `src/tcs/tcs_auth_mgr.c:315`.
- `TPM_LoadAuthContext` at `0x000000000000d480`, mapped to `src/tcs/tcs_auth_mgr.c:560`.
- `TCSP_ReadCounter_Internal` at `0x000000000002a810`, mapped to `src/tcs/tcsi_counter.c:31`.

The `auth_mgr_check` disassembly iterates the TCS authentication mapping table, considers active entries, and compares the supplied TCS context handle and TPM authentication handle against an entry. The TrouSerS TSS Low Level Design describes the same contract: success is returned when the TCS context maps to the supplied TPM auth handle; no mapping produces an internal error. When the matching entry contains saved authentication-context data, `auth_mgr_check` calls `TPM_LoadAuthContext`; a specific return path swaps out another context and retries. This is authentication-session bookkeeping and restoration, not a check of the operating-system process identity or proof that the caller knows the TPM owner secret.

The helper's disassembly constructs the TPM command using ordinal `0xB7`, which the TPM 1.2 normative ordinal table identifies as `TPM_ORD_LoadAuthContext`. That table classifies the command as RQU, with neither AUTH1 nor AUTH2 required. Its purpose in this path is to restore previously saved TPM authorization-session context; the call itself is not an owner-authentication operation.

The four mutating counter implementations directly call `auth_mgr_check` at these addresses in the exact matched binary:

| Internal TCS function | Direct call to `auth_mgr_check` |
|---|---:|
| `TCSP_CreateCounter_Internal` | `0x2a96e` |
| `TCSP_IncrementCounter_Internal` | `0x2aa76` |
| `TCSP_ReleaseCounter_Internal` | `0x2ab4d` |
| `TCSP_ReleaseCounterOwner_Internal` | `0x2ac2d` |

`TCSP_ReadCounter_Internal` does not directly call `auth_mgr_check`; its disassembly follows a separate TCS-context validation path and submits ordinal `0xDE`.

The TPM 1.2 normative ordinal table also distinguishes the TPM command authorization tags:

| TPM command | Ordinal | TCG command-table authorization |
|---|---:|---|
| `TPM_CreateCounter` | `0xDC` | AUTH1 |
| `TPM_IncrementCounter` | `0xDD` | AUTH1 |
| `TPM_ReadCounter` | `0xDE` | RQU; no AUTH1/AUTH2 |
| `TPM_ReleaseCounter` | `0xDF` | AUTH1 |
| `TPM_ReleaseCounterOwner` | `0xE0` | AUTH1 |
| `TPM_LoadAuthContext` | `0xB7` | RQU; no AUTH1/AUTH2 |

Therefore, the direct `auth_mgr_check` calls are a check that the TCS context owns the referenced TSS authentication-session mapping and that a saved TPM auth context can be restored when needed. The TPM's AUTH1 exchange is the separate command-level authorization mechanism for create, increment, release, and release-owner. Neither the mapping lookup nor session restoration establishes the OS caller's identity, isolates local processes, proves that a particular caller possesses the owner secret, or verifies the runtime command-filter policy. The normative command table establishes the command's required authorization tag; it does not prove the deployed secret custody or successful HMAC/session behavior in this runtime.

ReadCounter's RQU classification is consistent with its separate implementation path: the TPM read command does not require AUTH1/AUTH2, although the TCS still validates its own caller context before dispatch. This must not be generalized to the mutating counter commands.

**Verified scope:** exact-binary static symbol/source mapping and disassembly only. **Still unverified:** active daemon state, local socket/IPC permissions, actual RPC reachability, effective command filtering, owner-secret/session custody, caller identity/isolation, and runtime AUTH1 success/failure behavior. No counter call, TPM command, NV operation, package installation, daemon start, or TPM mutation occurred. The active counter ID `0x033C55B0` remains untouched.

References: TCG, *TPM Main Part 2 — TPM Structures*, Specification 1.2, Level 2 Revision 116, Section 17 normative ordinal table (pages 126–128): https://medias.cdn.trustedcomputinggroup.org/production/TPM_Main_Part_2_TPM_Structures_v1_2_rev116_01032011_8678877136.pdf ; TrouSerS, *TSS Low Level Design*, `auth_mgr_check` description: https://ftp.iij.ad.jp/pub/NetBSD/NetBSD-release-9/src/crypto/external/cpl/trousers/dist/doc/LTC-TSS_LLD_08_r2.pdf#page=60.


## 1.5 Debian Trixie package and service-boundary review (static/read-only; 2026-12-30)

The remaining package-side service-boundary review was performed on the separate Debian 13 Trixie Syntra OS test host, hostname `syntra` (ThinkPad T440p). The Debian `trousers 0.3.15-0.4` and matching debug packages remained staged under the user's cache; neither package was installed, and no maintainer script was executed. The maintainer scripts were extracted from the package archive and inspected as text.

### Packaged service definitions

- The staged `tcsd.service` systemd unit uses `Type=forking` and `ExecStart=/usr/sbin/tcsd`. It declares no `User=`, `Group=`, or systemd sandbox directives. The staged `trousers.service` path is a symlink to the same service definition.
- The staged SysV init script sets `USER="tss"` and passes `--user tss` to `start-stop-daemon`. That option selects/matches a process user; it is not `--chuid` and does not itself drop privileges.
- Earlier exact-binary static analysis found that `tcsd` initializes its configuration and persistent store before calling `setgid(tss)` and `setuid(tss)`. The persistent-store file may therefore be opened/created before the privilege drop. The static sequence does not establish that the packaged launch path provides a least-privilege boundary.

### Maintainer-script startup behavior

The extracted Debian `postinst` configures `/etc/tcsd.conf` as `root:tss` mode `0640`, registers the SysV init script, unmasks `tcsd.service`, and on first installation enables the service by default. It then attempts startup through the SysV helper and, when systemd is running, through `deb-systemd-invoke start tcsd.service`; service-start errors on the systemd path are ignored by the script. The `prerm` requests service stop during removal. These scripts were inspected but never executed.

**Safety consequence:** installing the staged package is not an acceptable next diagnostic step. A normal first installation would attempt to enable and start the daemon, and startup may initialize or alter the persistent store. Do not install the package or start the service as part of this investigation.

### Effective host observations and limits

At the time of the read-only host review:

- `/dev/tpm0` was `crw-rw----` (mode `0660`), owner `tss`, group `root`.
- `/var/lib/tpm` was a `tss:tss` directory with mode `0755`; no regular persistent-store file (`system.data`) was present.
- `/etc/tcsd.conf` was absent. Both `tcsd.service` and `trousers.service` were inactive, and no running `tcsd` process or TCP 30003 listener was observed.
- The staged `tcsd.conf` documents `remote_ops` as a filter for non-local remote TSPs. Its default does not provide local process isolation; local clients are not restricted by that setting.

This separates three distinct properties: network exposure, local caller isolation, and TPM command authorization. The package-side static review and the listed host metadata are **VERIFIED**. The effective installed-service configuration (there was no installed package configuration), runtime RPC reachability, effective local socket/device caller isolation, active command filtering, owner-secret/session custody, and successful owner-authorized counter invocation remain **UNVERIFIED**. Staged-file ownership/modes are not treated as installed-file permissions.

No package was installed, no maintainer script was run, no service was started/stopped/reloaded, no configuration or filesystem permission was changed, and no TPM command/counter/NV operation was invoked during this review. The active counter ID `0x033C55B0` remains untouched.

## 2. TPM 1.2 counter semantics that constrain the design

The TCG TPM 1.2 Main Part 1 Design Principles specification, Section 17, Revision 94, states:

- The TPM supports at least four concurrent monotonic counters.
- Establishing a new counter must not reuse a previous counter value.
- The counter design must not wear out in its first seven years of operation and must support incrementing at least once every five seconds; the TPM may throttle requests or return `TPM_E_COUNTERUSAGE` when usage requirements would be violated.
- After a successful `TPM_Startup(ST_CLEAR)`, the first successful `TPM_IncrementCounter` selects the counter handle for that startup. An increment using a different handle must fail.
- `TPM_CreateCounter` does not select the counter handle.

TPM Main Part 2 defines `TPM_STCLEAR_DATA.countID` as the handle for the current monotonic counter and requires it to be reset to NULL on each `TPM_Startup(ST_CLEAR)`. Thus the counter objects may persist while the selected handle is a startup-scoped value. The four-counter capacity must not be confused with the ability to increment four independent handles during one boot: only the handle selected by the first successful increment may be incremented in that startup interval.

The observed non-sentinel `active_counter_id` therefore means a counter handle was already selected when the capability query ran. Its provenance is unknown. SyntraKey must not try a different handle during this startup interval, and must not assume the existing handle belongs to SyntraKey.

The TSP/TCS distinction is therefore decisive. The TSP surface in this Debian package provides a current-counter read wrapper under the implementation-specific name `Tspi_TPM_ReadCounter`; create/increment are not declared as TSP methods. The TCS-level `Tcsip_*` interface separately specifies read/create/increment/release functions that result in TPM calls. These are TCS API operations associated with the TCS TPM Parameter Block Generator, not `Tspi_*` methods and not the non-TPM-call `Tcsi_*` operations. The specification expects service providers to obtain TPM services through the shared TCS, but that shared command path is not exclusive to SyntraKey and does not make multi-call anchor/store updates transactional. Exact Debian counter-dispatch code inclusion and the static TCS auth-session mapping/restoration path are verified by the matching Build-ID disassembly; actual service/RPC reachability, effective AUTH1 secret custody and runtime authorization, caller access control, and transport protection remain unverified. Do not invoke the counter calls as an exploratory test.

The TCG TSS 1.2 `TPM_COUNTER_VALUE` structure contains a four-byte label and a 32-bit counter value. It does not contain a store ID, evidence digest, schema version, generation tuple, or pending transaction. The TPM 1.2 command family consists of `TPM_CreateCounter`, `TPM_IncrementCounter`, `TPM_ReadCounter`, `TPM_ReleaseCounter`, and `TPM_ReleaseCounterOwner`; none of those command names implies an atomic compare-and-swap of a complete application checkpoint.

### TCS serialization: useful primitive, insufficient transaction boundary

The TSS 1.2 architecture requires one shared TCS per platform operating system and single-threaded TPM access through it. The TDDL must connect only to the TCS, and TPM commands sent to the TDDL must be serialized (Sections 1.9.2–1.9.3). The TCS exposes TPM-call operations with the `Tcsip_*` prefix; the specification provides C and IDL definitions for the monotonic-counter family, with the TCS TPM Parameter Block Generator responsible for producing TPM command byte streams (Sections 1.9.2.5 and 5.8.2.14). Service providers obtain TPM services through the shared TCS rather than addressing the TPM device independently.

The specification's statement that each TCS interface operation is intended to be atomic is in an informative comment (Section 1.9.2.1). Treat it as design intent, not as a normative guarantee of crash-safe atomicity. In any case, one operation's intended atomicity does not make a sequence spanning counter create/increment, a local database commit, and checkpoint finalization into one transaction.

It is not, by itself, a SyntraKey anchor coordinator:

- The TCS is shared by service providers; any service provider must be allowed to connect and obtain services. It is not an exclusive SyntraKey ownership claim.
- TSS 1.2 warns that counter create, increment, and release must be restricted to platform-owner-authorized use; it leaves the implementation mechanism to the operating system. Command filtering and policy are therefore a required part of any Debian deployment review (Sections 5.8.2.14 and 1.9.5).
- The TCS system-service boundary must not transfer raw authentication data directly from service providers. Counter authorization/session custody and transport protection must follow the TSS design and be verified against the actual implementation.
- Exact Debian `tcsd` counter-dispatch code inclusion is verified by the Build-ID-matched debug symbols. Runtime IPC/RPC reachability, command filtering, and caller access policy remain unverified.
- A SyntraKey-specific coordinator would still need durable protocol state, exact transaction binding, crash/restart reconciliation, authorization isolation, and protection against other authorized service providers interfering with its anchor state.

Accordingly, TCS is a **research-relevant shared TPM service boundary**, not an approved rollback-anchor backend. No TCS counter call has been invoked.

## 3. SyntraKey architecture decision

### Counter alone: rejected

A TPM 1.2 monotonic counter by itself does **not** implement SyntraKey's anchor contract. The contract binds:

- installation and anchor identity;
- generation and evidence sequence;
- exact evidence digest and schema version;
- one exact pending transaction and its previous/candidate checkpoints;
- atomic prepare/commit behavior, durable readback, and deterministic crash recovery.

A counter provides a monotonic scalar and selected-handle semantics. It does not independently store or atomically compare that complete record. A counter-only adapter would overstate the protection and is not approved.

### Counter as one component: research remains open

A compound construction might pair one serialized TPM counter with a separately authenticated, durable checkpoint journal or protected TPM record. That is only a research candidate. It must prove, not assume:

1. durable and authenticated binding of every counter value to the exact store ID, generation, sequence, digest, schema, and transaction ID;
2. a single system-wide writer across reboot and all local processes, with the same counter handle selected after each `TPM_Startup(ST_CLEAR)`;
3. ownership and authorization custody, and inability of ordinary application clients to select or advance a different counter;
4. durable persistence, atomicity or explicitly safe torn-write detection for the associated record;
5. readback/reconciliation after lost responses, process termination, power loss, stale backup restore, TPM reset/clear, replacement, and missing/corrupt journal state;
6. capacity, endurance, throttling, and recovery behavior on the exact target model and firmware.

TPM NV storage or a TPM-protected signing key may be investigated as part of a compound design, but no NV capacity, NV write atomicity, or signing/isolation property has been established by this capability query. A separate journal does not become trustworthy merely because it is stored beside SQLite.

## 4. Current safety boundary

- Do not use or modify `0x033C55B0`; its provenance and authorization are unknown.
- Do not create, increment, or release any monotonic counter on the test TPM.
- Do not define, read, write, or release TPM NV indices as part of this evaluation.
- Do not install TrouSerS or enable its packaged system service for this work.
- Do not bypass the TSS coordinator with direct raw device calls or an unreviewed TDDL client.
- The separate active development host `gd2bk1ng-Alice-Key` is Linux Mint 22.3 and currently exposes no TPM device nodes or sysfs TPM entry; its physical TPM presence is unknown. Do not infer its hardware state from this Debian 13 `syntra` T440p test host.

## 5. Next engineering sequence

1. The test-host SMBIOS and TSS interface inspections are complete: no standard Type 43 record appeared; Lenovo OEM Type 134 reports vendor ID `STM ` (STMicroelectronics); exact TPM part/revision/firmware remain unknown. The staged public TSP header declares `Tspi_TPM_ReadCounter`; the TCS header declares the full `Tcsip_*` counter family. The staged `libtspi.so` exports `Tspi_TPM_ReadCounter` plus RPC/transport counter symbols. No such function was called.
2. The package-side read-only Debian service-boundary review is complete and recorded in Section 1.5. The staged unit and maintainer-script review shows that package installation would attempt to enable/start `tcsd`; do not install it. Runtime RPC reachability, effective local caller isolation/command filtering, owner-secret/session custody, and successful owner-authorized invocation remain unverified.
3. The independent read-only inventory on the active MiTAC Alice Key development host is complete and recorded in the development-status checkpoint: Linux Mint 22.3, no TPM device nodes/sysfs entry, no SMBIOS Type 43 record, no ACPI TPM/TPM2 table, and kernel detection reports no TPM chip. Physical TPM presence remains unknown; no TPM hardware query was performed on this host.
4. The deterministic, dependency-free in-memory reference model for `read_state / prepare / commit_pending / readback` is now merged as Guardian PR #181 (merge commit `55aea5a271897b0a846e2fc36edb3d7e8c943490`; exact PR head `a7d94ddab9f5359832f823cd4d3a76b0eb6e62ec`). Its stable and Rust 1.88 model workflow, Guardian CI, CodeQL, and Third-party License Policy passed. The model performs no filesystem, SQLite, network, cryptographic, TPM, or hardware I/O and does not prove durable backend behavior.
5. Only after further adversarial model review and independent machine/backend evidence, evaluate whether a compound hardware backend can implement the same contract without relying on undocumented TPM or filesystem atomicity.
6. Keep hardware mutation disabled until a separately reviewed authorization, custody, and recovery plan is approved.

## References

- TCG, *TPM Main Part 1 — Design Principles*, Specification 1.2, Level 2 Revision 94, Section 17 (monotonic counter requirements): https://medias.cdn.trustedcomputinggroup.org/production/Main_Part1_Rev94_b944750a3b.pdf
- TCG, *TPM Main Part 2 — TPM Structures*, Specification 1.2, Level 2 Revision 116, Section 7.5 (`TPM_STCLEAR_DATA.countID`): https://medias.cdn.trustedcomputinggroup.org/production/TPM_Main_Part_2_TPM_Structures_v1_2_rev116_01032011_8678877136.pdf
- TCG, *TPM Main Part 3 — Commands*, Specification 1.2, Level 2 Revision 94, Section 25 (counter command family): https://medias.cdn.trustedcomputinggroup.org/production/TPM_main_1_2_Rev94_part_3_b96fe3f25a.pdf
- TCG, *Software Stack (TSS) Specification*, Version 1.2: Sections 1.9.2–1.9.2.1 (shared TCS, one TCS per platform OS, single-threaded TPM access, and TCS service-provider boundary); Section 1.9.2.5 (TCS TPM Parameter Block Generator, `TcsipBG`); Section 2.1 (`Tcsi` versus `Tcsip` naming); Section 4.3.4.23.1 (TSP `Tspi_TPM_ReadCurrentCounter`); Sections 5.8.2.14.1–5.8.2.14.5 (TCS `Tcsip_*` counter functions); Section 2.6.8 (`TPM_COUNTER_VALUE` and counter capability properties): https://medias.cdn.trustedcomputinggroup.org/production/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf
- TCG, *Protection Profile PC Client Specific TPM 1.2*, Level 2 Revision 116, Section 4 (counter and NV operation/authorization overview): https://medias.cdn.trustedcomputinggroup.org/production/PC_Client_TPM_PP_1_3_for_TPM_1_2_Level_2_V116_03a736faa1.pdf
- OpenDMI, reverse-engineered [Lenovo TPM Info SMBIOS Type 134 layout](https://opendmi.org/reference/specs/lenovo/tpm-info.html) and [Type 134 parser reference](https://opendmi.org/reference/api/c/dmi_lenovo_tpm_info.3.html). These identify the vendor-ID field layout; the machine-specific bytes are user-provided DMI output.
- Debian Trixie [`tcsd(8)`](https://manpages.debian.org/trixie/trousers/tcsd.8.en.html) and [`tcsd.conf(5)`](https://manpages.debian.org/trixie/trousers/tcsd.conf.5.en.html) (source package `trousers 0.3.15-0.4`) describe socket access, `remote_ops`, and the localhost any-ordinal default.
- Pinned upstream TrouSerS source: [`rpc_tcstp_tcs.h`](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/include/rpc_tcstp_tcs.h) shows counter RPC handlers conditional on `TSS_BUILD_COUNTER`; [`tcsd_ops.h`](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/include/tcsd_ops.h) lists remote operation groups. These source files are upstream implementation evidence, not proof of the exact staged Debian runtime build.

The physical capability values above are user-supplied test output. The standards references establish protocol semantics, not this specific TPM's durability, endurance, authorization state, or production suitability.
