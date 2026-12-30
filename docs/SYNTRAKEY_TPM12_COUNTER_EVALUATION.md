# TPM 1.2 Monotonic-Counter Evaluation

**Status: READ-ONLY HARDWARE CAPABILITY VERIFIED; COUNTER-ONLY BACKEND REJECTED; COMPOUND BACKEND UNSELECTED.**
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

The TCS is a shared platform service: the specification requires that any service provider be allowed to connect and obtain TCS services, requires one TCS per platform operating system, and requires the TCS to provide single-threaded access to the TPM (Sections 1.9.2 and 1.9.2.1). Section 5.8.2.14 explicitly warns that counter creation, increment, and release must be restricted to use authorized by the platform owner, while noting that the method of enforcing this restriction varies by operating system. The TSS command-filtering section (1.9.5) describes implementation policy for allowed commands. TrouSerS's upstream `tcsd(8)` and `tcsd.conf(5)` documentation adds an important scope limitation: `remote_ops` controls TCS commands available to non-local hosts; when unset, remote operations are denied, but local-host connections are documented as allowing any ordinal by default. The upstream `tcsd_ops.h` remote-operation groups do not list the counter commands. Therefore, an unset `remote_ops` setting is **not** a local application access-control boundary and must not be described as restricting local counter callers. The exact Debian Trixie package's configuration, daemon build, local socket/port permissions, and any downstream patches still need direct inspection.

TrouSerS's upstream RPC wrapper declarations in `rpc_tcstp_tcs.h` put the counter handlers under `#ifdef TSS_BUILD_COUNTER`; when that build option is absent, the wrappers resolve to an error stub. This makes the exact staged Debian `tcsd` binary and its package build configuration material evidence: public headers or upstream source do not by themselves prove that the Debian runtime includes counter dispatch. The TCS interface's statement that each operation is intended to be atomic appears in an informative comment; it is a design intention, not a guarantee of a multi-operation transaction. If TCS runs as a system service, the specification prohibits transferring raw authentication data directly from a service provider to TCS; the relevant authorization and transport/session design must be respected.

This provides a standard platform-wide TPM command serialization point, but **not** a SyntraKey-exclusive writer or a transaction spanning a counter call, local-store commit, and checkpoint finalization. Shared service-provider access means TCS serialization alone does not establish SyntraKey ownership or policy isolation. The staged headers prove the `Tcsip_*` declarations exist, and the TCG specification defines C/IDL TCS operations; they do not prove that the exact Debian `tcsd` build includes counter dispatch, exposes those methods through its local service/RPC path, or applies an appropriate command filter and protected authorization/session policy. Those runtime and access-control details remain **UNVERIFIED**; no counter function was called.

All checks above read extracted files or ELF symbol tables only. No TPM connection, counter operation, NV operation, ownership change, or key operation occurred.

## 2. TPM 1.2 counter semantics that constrain the design

The TCG TPM 1.2 Main Part 1 Design Principles specification, Section 17, Revision 94, states:

- The TPM supports at least four concurrent monotonic counters.
- Establishing a new counter must not reuse a previous counter value.
- The counter design must not wear out in its first seven years of operation and must support incrementing at least once every five seconds; the TPM may throttle requests or return `TPM_E_COUNTERUSAGE` when usage requirements would be violated.
- After a successful `TPM_Startup(ST_CLEAR)`, the first successful `TPM_IncrementCounter` selects the counter handle for that startup. An increment using a different handle must fail.
- `TPM_CreateCounter` does not select the counter handle.

TPM Main Part 2 defines `TPM_STCLEAR_DATA.countID` as the handle for the current monotonic counter and requires it to be reset to NULL on each `TPM_Startup(ST_CLEAR)`. Thus the counter objects may persist while the selected handle is a startup-scoped value. The four-counter capacity must not be confused with the ability to increment four independent handles during one boot: only the handle selected by the first successful increment may be incremented in that startup interval.

The observed non-sentinel `active_counter_id` therefore means a counter handle was already selected when the capability query ran. Its provenance is unknown. SyntraKey must not try a different handle during this startup interval, and must not assume the existing handle belongs to SyntraKey.

The TSP/TCS distinction is therefore decisive. The TSP surface in this Debian package provides a current-counter read wrapper under the implementation-specific name `Tspi_TPM_ReadCounter`; create/increment are not declared as TSP methods. The TCS-level `Tcsip_*` interface separately specifies read/create/increment/release functions that result in TPM calls. These are TCS API operations associated with the TCS TPM Parameter Block Generator, not `Tspi_*` methods and not the non-TPM-call `Tcsi_*` operations. The specification expects service providers to obtain TPM services through the shared TCS, but that shared command path is not exclusive to SyntraKey and does not make multi-call anchor/store updates transactional. The exact Debian service/RPC exposure, counter build support, authorization/session lifecycle, caller access control, secret custody, and transport protection remain unverified; do not invoke the counter calls as an exploratory test.

The TCG TSS 1.2 `TPM_COUNTER_VALUE` structure contains a four-byte label and a 32-bit counter value. It does not contain a store ID, evidence digest, schema version, generation tuple, or pending transaction. The TPM 1.2 command family consists of `TPM_CreateCounter`, `TPM_IncrementCounter`, `TPM_ReadCounter`, `TPM_ReleaseCounter`, and `TPM_ReleaseCounterOwner`; none of those command names implies an atomic compare-and-swap of a complete application checkpoint.

### TCS serialization: useful primitive, insufficient transaction boundary

The TSS 1.2 architecture requires one shared TCS per platform operating system and single-threaded TPM access through it. The TDDL must connect only to the TCS, and TPM commands sent to the TDDL must be serialized (Sections 1.9.2–1.9.3). The TCS exposes TPM-call operations with the `Tcsip_*` prefix; the specification provides C and IDL definitions for the monotonic-counter family, with the TCS TPM Parameter Block Generator responsible for producing TPM command byte streams (Sections 1.9.2.5 and 5.8.2.14). Service providers obtain TPM services through the shared TCS rather than addressing the TPM device independently.

The specification's statement that each TCS interface operation is intended to be atomic is in an informative comment (Section 1.9.2.1). Treat it as design intent, not as a normative guarantee of crash-safe atomicity. In any case, one operation's intended atomicity does not make a sequence spanning counter create/increment, a local database commit, and checkpoint finalization into one transaction.

It is not, by itself, a SyntraKey anchor coordinator:

- The TCS is shared by service providers; any service provider must be allowed to connect and obtain services. It is not an exclusive SyntraKey ownership claim.
- TSS 1.2 warns that counter create, increment, and release must be restricted to platform-owner-authorized use; it leaves the implementation mechanism to the operating system. Command filtering and policy are therefore a required part of any Debian deployment review (Sections 5.8.2.14 and 1.9.5).
- The TCS system-service boundary must not transfer raw authentication data directly from service providers. Counter authorization/session custody and transport protection must follow the TSS design and be verified against the actual implementation.
- The exact Debian `tcsd` counter dispatch/build support, IPC/RPC exposure, command filtering, and caller access policy have not been established by the header/ELF inspection.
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
- Do not infer the active fanless development host's TPM generation or capabilities from the separate `syntra` host.

## 5. Next engineering sequence

1. The test-host SMBIOS and TSS interface inspections are complete: no standard Type 43 record appeared; Lenovo OEM Type 134 reports vendor ID `STM ` (STMicroelectronics); exact TPM part/revision/firmware remain unknown. The staged public TSP header declares `Tspi_TPM_ReadCounter`; the TCS header declares the full `Tcsip_*` counter family. The staged `libtspi.so` exports `Tspi_TPM_ReadCounter` plus RPC/transport counter symbols. No such function was called.
2. Review the exact Debian Trixie `tcsd` runtime implementation, compiled counter support, service/IPC exposure, authorization/session handling, and caller-access policy without starting the service or invoking TPM counter operations. Do not infer these details solely from upstream source or header declarations.
3. Run the generation-aware read-only TPM inventory independently on the active Debian 13 fanless development host and preserve it as a separate machine record. Do not infer its TPM generation or capabilities from the `syntra` ThinkPad.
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
- Upstream TrouSerS 0.3.x pinned source: [`rpc_tcstp_tcs.h`](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/include/rpc_tcstp_tcs.h) shows counter RPC handlers conditional on `TSS_BUILD_COUNTER`; [`tcsd_ops.h`](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/include/tcsd_ops.h) lists remote operation groups; [`tcsd(8)`](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/man/man8/tcsd.8.in) and [`tcsd.conf(5)`](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/man/man5/tcsd.conf.5.in) document `remote_ops` as remote-host policy and localhost's default access. These pinned upstream files do not substitute for the exact Debian Trixie package/binary inspection.

The physical capability values above are user-supplied test output. The standards references establish protocol semantics, not this specific TPM's durability, endurance, authorization state, or production suitability.
