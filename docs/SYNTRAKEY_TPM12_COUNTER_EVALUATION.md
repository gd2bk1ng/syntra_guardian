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

The Debian TrouSerS packages were downloaded and extracted into the temporary staging directory; they were not installed. A recursive text search of the extracted `usr/include/tss` header tree returned **no matches** for `Tspi_TPM_ReadCurrentCounter`, `Tspi_TPM_CreateCounter`, `Tspi_TPM_IncrementCounter`, `TPM_CreateCounter`, or `TPM_IncrementCounter`.

This is specifically a source-header search result. It does not establish whether a staged shared library exports a similarly named symbol, whether a lower-level command is available through another interface, or whether another package/header path contains a declaration. A read-only exported-symbol inspection of the staged libraries remains separate work. The check itself read extracted files only and made no TPM connection or mutation.

## 2. TPM 1.2 counter semantics that constrain the design

The TCG TPM 1.2 Main Part 1 Design Principles specification, Section 17, Revision 94, states:

- The TPM supports at least four concurrent monotonic counters.
- Establishing a new counter must not reuse a previous counter value.
- The counter design must not wear out in its first seven years of operation and must support incrementing at least once every five seconds; the TPM may throttle requests or return `TPM_E_COUNTERUSAGE` when usage requirements would be violated.
- After a successful `TPM_Startup(ST_CLEAR)`, the first successful `TPM_IncrementCounter` selects the counter handle for that startup. An increment using a different handle must fail.
- `TPM_CreateCounter` does not select the counter handle.

TPM Main Part 2 defines `TPM_STCLEAR_DATA.countID` as the handle for the current monotonic counter and requires it to be reset to NULL on each `TPM_Startup(ST_CLEAR)`. Thus the counter objects may persist while the selected handle is a startup-scoped value. The four-counter capacity must not be confused with the ability to increment four independent handles during one boot: only the handle selected by the first successful increment may be incremented in that startup interval.

The observed non-sentinel `active_counter_id` therefore means a counter handle was already selected when the capability query ran. Its provenance is unknown. SyntraKey must not try a different handle during this startup interval, and must not assume the existing handle belongs to SyntraKey.

The TCG Software Stack 1.2 specification documents the TSP call `Tspi_TPM_ReadCurrentCounter`; it does not define TSP-level `Tspi_TPM_CreateCounter` or `Tspi_TPM_IncrementCounter` calls. However, the staged Debian `usr/include/tss` header search found no textual match for any of those names. The specification therefore establishes the documented interface, but the header result does not establish that this particular Debian TrouSerS build declares or exports the read call. A separate read-only shared-library symbol inspection is still needed before making a package-specific linkability claim. Any future create/increment path would require a separately reviewed privileged OS-level authority and one system-wide serialized coordinator, with an explicit authorization boundary; SyntraKey must not expose raw counter mutation as a per-process TSP operation.

The TCG TSS 1.2 `TPM_COUNTER_VALUE` structure contains a four-byte label and a 32-bit counter value. It does not contain a store ID, evidence digest, schema version, generation tuple, or pending transaction. The TPM 1.2 command family consists of `TPM_CreateCounter`, `TPM_IncrementCounter`, `TPM_ReadCounter`, `TPM_ReleaseCounter`, and `TPM_ReleaseCounterOwner`; none of those command names implies an atomic compare-and-swap of a complete application checkpoint.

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

1. The test-host SMBIOS and extracted-header checks are complete: no standard Type 43 record appeared; Lenovo OEM Type 134 reports vendor ID `STM ` (STMicroelectronics); the exact TPM part/revision/firmware remain unknown; and the extracted TSS header search found none of the five queried counter API spellings. The staged shared-library export surface is not yet verified.
2. Inspect the staged Debian `libtspi`/TSS shared-library exports read-only, if the temporary package staging directory is still present. Treat exported symbols as API-surface evidence only, not as authorization to call them.
3. Run the generation-aware read-only TPM inventory independently on the active Debian 13 fanless development host and preserve it as a separate machine record. Do not infer its TPM generation or capabilities from the `syntra` ThinkPad.
4. The deterministic, dependency-free in-memory reference model for `read_state / prepare / commit_pending / readback` is now merged as Guardian PR #181 (merge commit `55aea5a271897b0a846e2fc36edb3d7e8c943490`; exact PR head `a7d94ddab9f5359832f823cd4d3a76b0eb6e62ec`). Its stable and Rust 1.88 model workflow, Guardian CI, CodeQL, and Third-party License Policy passed. The model performs no filesystem, SQLite, network, cryptographic, TPM, or hardware I/O and does not prove durable backend behavior.
5. Only after further adversarial model review and independent machine/backend evidence, evaluate whether a compound hardware backend can implement the same contract without relying on undocumented TPM or filesystem atomicity.
6. Keep hardware mutation disabled until a separately reviewed authorization, custody, and recovery plan is approved.

## References

- TCG, *TPM Main Part 1 — Design Principles*, Specification 1.2, Level 2 Revision 94, Section 17 (monotonic counter requirements): https://medias.cdn.trustedcomputinggroup.org/production/Main_Part1_Rev94_b944750a3b.pdf
- TCG, *TPM Main Part 2 — TPM Structures*, Specification 1.2, Level 2 Revision 116, Section 7.5 (`TPM_STCLEAR_DATA.countID`): https://medias.cdn.trustedcomputinggroup.org/production/TPM_Main_Part_2_TPM_Structures_v1_2_rev116_01032011_8678877136.pdf
- TCG, *TPM Main Part 3 — Commands*, Specification 1.2, Level 2 Revision 94, Section 25 (counter command family): https://medias.cdn.trustedcomputinggroup.org/production/TPM_main_1_2_Rev94_part_3_b96fe3f25a.pdf
- TCG, *Software Stack (TSS) Specification*, Version 1.2, Section 4.3.4.23.1 (`Tspi_TPM_ReadCurrentCounter`) and Section 2.6.8 (counter capability properties and `TPM_COUNTER_VALUE`): https://medias.cdn.trustedcomputinggroup.org/production/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf
- TCG, *Protection Profile PC Client Specific TPM 1.2*, Level 2 Revision 116, Section 4 (counter and NV operation/authorization overview): https://medias.cdn.trustedcomputinggroup.org/production/PC_Client_TPM_PP_1_3_for_TPM_1_2_Level_2_V116_03a736faa1.pdf
- OpenDMI, reverse-engineered [Lenovo TPM Info SMBIOS Type 134 layout](https://opendmi.org/reference/specs/lenovo/tpm-info.html) and [Type 134 parser reference](https://opendmi.org/reference/api/c/dmi_lenovo_tpm_info.3.html). These identify the vendor-ID field layout; the machine-specific bytes are user-provided DMI output.

The physical capability values above are user-supplied test output. The standards references establish protocol semantics, not this specific TPM's durability, endurance, authorization state, or production suitability.
