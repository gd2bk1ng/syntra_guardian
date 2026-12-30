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

The five `Tcsip_*` declarations are a separate TCS-layer interface, not TSP wrappers. The TCG specification defines the `Tcsip` prefix for TCS interface functions that result in a TPM call (Section 2.1) and defines the monotonic-counter TCS operations in Section 5.8.2.14. The TCS architecture specifies one TCS per platform operating system, shared by service providers, with single-threaded TPM access; any service provider must be permitted to connect to and obtain TCS services. Individual TCS interface operations are intended to be atomic. If TCS runs as a system service, the specification also prohibits transferring raw authentication data from a service provider directly to TCS.

This creates a standard command-level serialization point, but **not** a SyntraKey-exclusive writer or a multi-call transaction lock. Atomicity of one TCS call does not make a sequence of counter creation/increment, local-store commit, and checkpoint finalization atomic. The standard's shared-service-provider model also means that TCS serialization alone does not establish SyntraKey ownership or policy isolation. Whether the staged Debian `tcsd` runtime exposes and enforces the expected TCS service/authorization/transport behavior remains **UNVERIFIED**; the header and ELF inspections did not call any of these functions.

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

The TSP/TCS distinction is therefore decisive. The TSP surface in this Debian package provides a current-counter read wrapper under the implementation-specific name `Tspi_TPM_ReadCounter`; create/increment are not declared as TSP methods. The TCS surface, in contrast, declares the full read/create/increment/release family as `Tcsip_*` functions. The TCG TSS architecture specifies shared, single-threaded TPM access through one TCS per platform OS, but it does not grant a service provider an exclusive multi-call transaction or SyntraKey-specific authority. The system-service transport must also respect the specification's prohibition on transferring raw authentication data directly from a service provider to TCS. A future design must separately prove Debian runtime exposure, session/authentication handling, caller access control, secret custody, and cross-operation coordination; do not invoke the TCS counter calls as an exploratory test.

The TCG TSS 1.2 `TPM_COUNTER_VALUE` structure contains a four-byte label and a 32-bit counter value. It does not contain a store ID, evidence digest, schema version, generation tuple, or pending transaction. The TPM 1.2 command family consists of `TPM_CreateCounter`, `TPM_IncrementCounter`, `TPM_ReadCounter`, `TPM_ReleaseCounter`, and `TPM_ReleaseCounterOwner`; none of those command names implies an atomic compare-and-swap of a complete application checkpoint.

### TCS serialization: useful primitive, insufficient transaction boundary

The TSS 1.2 TCS architecture is a potentially useful lower-level coordination primitive: it provides a shared service per platform, a single-threaded TPM access path, and atomicity at the individual TCS operation boundary. This can serialize calls to the TPM and is materially different from each process opening the TPM device directly.

It is not, by itself, a SyntraKey anchor coordinator:

- The TCS is shared by service providers; the specification says access must not be restricted to only a TSP. This is not an exclusive SyntraKey ownership claim.
- The atomicity statement applies to each TCS interface operation, not a sequence spanning counter operations and a separate local database commit.
- The TCS API requires TPM authorization/session parameters for counter create/increment operations. Their custody, transport protection, and the staged Debian daemon's actual enforcement have not been validated here.
- A SyntraKey-specific coordinator would still need durable protocol state, exact transaction binding, crash/restart reconciliation, authorization isolation, and proof that other service providers cannot interfere with the selected anchor state.

Accordingly, the TCS interface is a **research-relevant service boundary**, not an approved rollback-anchor backend. No TCS counter call has been invoked.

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
- TCG, *Software Stack (TSS) Specification*, Version 1.2: Section 1.9.2–1.9.2.1 (shared TCS, one TCS per platform OS, single-threaded TPM access, and TCS system-service security boundary); Section 2.1 (`Tcsip` naming); Section 4.3.4.23.1 (TSP `Tspi_TPM_ReadCurrentCounter`); Section 5.8.2.14.1–5.8.2.14.5 (TCS counter read/create/increment/release functions); Section 2.6.8 (`TPM_COUNTER_VALUE` and counter capability properties): https://medias.cdn.trustedcomputinggroup.org/production/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf
- TCG, *Protection Profile PC Client Specific TPM 1.2*, Level 2 Revision 116, Section 4 (counter and NV operation/authorization overview): https://medias.cdn.trustedcomputinggroup.org/production/PC_Client_TPM_PP_1_3_for_TPM_1_2_Level_2_V116_03a736faa1.pdf
- OpenDMI, reverse-engineered [Lenovo TPM Info SMBIOS Type 134 layout](https://opendmi.org/reference/specs/lenovo/tpm-info.html) and [Type 134 parser reference](https://opendmi.org/reference/api/c/dmi_lenovo_tpm_info.3.html). These identify the vendor-ID field layout; the machine-specific bytes are user-provided DMI output.

The physical capability values above are user-supplied test output. The standards references establish protocol semantics, not this specific TPM's durability, endurance, authorization state, or production suitability.
