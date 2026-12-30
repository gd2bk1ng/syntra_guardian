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

## 2. TPM 1.2 counter semantics that constrain the design

The TCG TPM 1.2 Main Part 1 Design Principles specification, Section 17, Revision 94, states:

- The TPM supports at least four concurrent monotonic counters.
- Establishing a new counter must not reuse a previous counter value.
- The counter design must not wear out in its first seven years of operation and must support incrementing at least once every five seconds; the TPM may throttle requests or return `TPM_E_COUNTERUSAGE` when usage requirements would be violated.
- After a successful `TPM_Startup(ST_CLEAR)`, the first successful `TPM_IncrementCounter` selects the counter handle for that startup. An increment using a different handle must fail.
- `TPM_CreateCounter` does not select the counter handle.

TPM Main Part 2 defines `TPM_STCLEAR_DATA.countID` as the handle for the current monotonic counter and requires it to be reset to NULL on each `TPM_Startup(ST_CLEAR)`. Thus the counter objects may persist while the selected handle is a startup-scoped value. The four-counter capacity must not be confused with the ability to increment four independent handles during one boot: only the handle selected by the first successful increment may be incremented in that startup interval.

The observed non-sentinel `active_counter_id` therefore means a counter handle was already selected when the capability query ran. Its provenance is unknown. SyntraKey must not try a different handle during this startup interval, and must not assume the existing handle belongs to SyntraKey.

The TCG Software Stack 1.2 specification's TSP monotonic-counter API section exposes `Tspi_TPM_ReadCurrentCounter`; it does not define TSP-level `Tspi_TPM_CreateCounter` or `Tspi_TPM_IncrementCounter` calls. The published API therefore does not give an ordinary TSP client a complete create/increment lifecycle. The TSS design literature describes counter creation and increment as OS-level operations so that independent applications do not race to advance shared monotonic state. Any future use needs one privileged, serialized system coordinator and a reviewed authorization boundary; it must not become a per-process counter API.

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

1. Complete read-only SMBIOS Type 43 and exact Debian package/header inspection on the `syntra` test host; confirm whether the vendor/firmware record exists and what counter API surface the extracted TSS headers actually expose.
2. Run the generation-aware read-only inventory independently on the active Debian 13 fanless development host and preserve that as a separate machine record.
3. Implement a deterministic, in-memory model of SyntraKey's backend-neutral `read_state / prepare / commit_pending / readback` contract. Add fault injection at every protocol boundary, concurrent-prepare tests, stale-restore cases, and ambiguous-response reconciliation. This is the next code slice; it does not touch TPM hardware.
4. Only after the model is adversarially tested, evaluate whether a compound hardware backend can implement the same contract without relying on undocumented TPM or filesystem atomicity.
5. Keep hardware mutation disabled until a separately reviewed authorization and recovery plan is approved.

## References

- TCG, *TPM Main Part 1 — Design Principles*, Specification 1.2, Level 2 Revision 94, Section 17 (monotonic counter requirements): https://medias.cdn.trustedcomputinggroup.org/production/Main_Part1_Rev94_b944750a3b.pdf
- TCG, *TPM Main Part 2 — TPM Structures*, Specification 1.2, Level 2 Revision 116, Section 7.5 (`TPM_STCLEAR_DATA.countID`): https://medias.cdn.trustedcomputinggroup.org/production/TPM_Main_Part_2_TPM_Structures_v1_2_rev116_01032011_8678877136.pdf
- TCG, *TPM Main Part 3 — Commands*, Specification 1.2, Level 2 Revision 94, Section 25 (counter command family): https://medias.cdn.trustedcomputinggroup.org/production/TPM_main_1_2_Rev94_part_3_b96fe3f25a.pdf
- TCG, *Software Stack (TSS) Specification*, Version 1.2, Section 4.3.4.23.1 (`Tspi_TPM_ReadCurrentCounter`) and Section 2.6.8 (counter capability properties and `TPM_COUNTER_VALUE`): https://medias.cdn.trustedcomputinggroup.org/production/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf
- TCG, *Protection Profile PC Client Specific TPM 1.2*, Level 2 Revision 116, Section 4 (counter and NV operation/authorization overview): https://medias.cdn.trustedcomputinggroup.org/production/PC_Client_TPM_PP_1_3_for_TPM_1_2_Level_2_V116_03a736faa1.pdf

The physical capability values above are user-supplied test output. The standards references establish protocol semantics, not this specific TPM's durability, endurance, authorization state, or production suitability.
