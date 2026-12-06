# G3 acceptance record

**Status:** The bounded-input, patch-budget, Schema V2 contract, and regression checks recorded below are verified on the feature branch. This record documents the tested checkpoint; it does not claim that every future G3 milestone or the entire Guardian product is complete.

## Verified checkpoint

- Repository: `gd2bk1ng/syntra_guardian`
- Branch: `g3/finding-identity-structured-evidence`
- Tested commit before this documentation update: `472cdf1`
- Working-tree state reported at verification: tracked files clean; four untracked result directories preserved locally.
- No source changes, merges, or changes to the reviewed third-party pull request were made during this evaluation.

## Acceptance checklist

### Bounded input collection and patch budget

- [x] The aggregate retained-patch limit is 2 MiB (2,097,152 bytes).
- [x] The budget accepts input exactly at the limit and rejects the next byte.
- [x] A missing patch does not consume patch-byte budget.
- [x] Collection stop reasons serialize explicitly in snake case.
- [x] When the aggregate patch budget is exceeded, collection stops before retaining the patch that would exceed the limit.
- [x] Incomplete input is not represented as a complete review; checks requiring unavailable diff evidence are not evaluated.

### Schema V2 contract

- [x] Input coverage records file-list completeness, retained file count, patch availability, patch bytes and limit, collection stop reason, and optional canonical input hash.
- [x] Canonical input hash is absent when the configured file-count or patch-byte bound is exceeded.
- [x] Stable finding identity is deterministic, versioned, and independent of presentation fields.
- [x] Duplicate/conflicting finding records are rejected.
- [x] Structured evidence is bounded; truncation is disclosed.
- [x] Missing patch evidence is distinct from an empty patch.
- [x] The production `ReviewReportV2::from_snapshot` builder and deterministic Schema V2 serialization are covered by tests.

### Compatibility and regression

- [x] The existing CLI continues to emit Schema V1.
- [x] The captured Schema V1 baseline fixture remains unchanged and passes.
- [x] Formatting check passes.
- [x] Full all-target test suite passes: 55 tests, 0 failures.

## Verification record

Commands run at commit `472cdf1`:

```bash
cargo fmt --all -- --check
CARGO_BUILD_JOBS=2 cargo test --locked --all-targets
```

Observed results:

| Test target | Passed | Failed |
| --- | ---: | ---: |
| Library unit tests | 25 | 0 |
| CLI unit tests | 16 | 0 |
| Baseline capture | 1 | 0 |
| Review engine integration | 7 | 0 |
| Trust boundary integration | 6 | 0 |
| **Total** | **55** | **0** |

The focused Schema V2 suite also passed independently: 22 passed, 0 failed. The targeted input-coverage/collection-stop-reason test passed: 1 passed, 0 failed. These focused runs are included in the 55-test all-target total only where they overlap; they are not added to that total.

## Real-world aggregate patch-budget exercise

A read-only review was run against the public draft pull request `Prysline/akimono#18` as an oversized-input test case.

- GitHub pre-screen: 633 changed files; aggregate returned patch bytes measured at 3,396,719 bytes, above the configured 2 MiB limit.
- The Guardian CLI retained/inspected 351 files before stopping at the configured aggregate patch limit.
- CLI exit code: 2.
- The emitted report was Schema V1, with `input_complete: false`.
- `GDN-DIFF-001` was `not_evaluated`; the report disclosed incomplete patch coverage.
- The CLI emitted a notice that it stopped at the configured 2 MiB combined patch limit.

**Interpretation:** this verifies fail-closed incomplete-review behavior under aggregate patch-budget pressure. It is not a successful complete review of that pull request, and it is not a security verdict about the third-party repository. The pre-screen aggregate is the total returned by the GitHub file listing; the local CLI intentionally did not retain all of those patches.

## Explicitly deferred

- **Schema V2 CLI migration:** intentionally deferred. The library API is implemented, while `src/main.rs` continues to serialize Schema V1. Moving the CLI to V2 is a separately approved breaking output change and must have its own compatibility/release plan and tests.
- **Schema V1 stop-reason detail:** the current V1 report uses a generic incomplete-listing limitation. The more precise `collection_stop_reason` is available in the V2 contract. Do not interpret the generic V1 wording as proof that the pagination bound was reached in the patch-budget exercise.
- Policy verification and build-revision provenance remain absent unless established by a trusted host-side process.

## Preserved local evidence

The following untracked result directories were present locally at the checkpoint and should be preserved:

- `g3-incomplete-input-20261206-060317/`
- `g3-live-reviews-20261206-054250/`
- `g3-patch-budget-20261206-063220/`
- `g3-repeat-20261206-055544/`

These are local evidence directories; this acceptance record does not claim they are committed or uploaded.

## Acceptance conclusion

The verified G3 work in this checkpoint satisfies the bounded-input and aggregate patch-budget safety behavior, the implemented Schema V2 library contract, and the existing Schema V1 compatibility regression. The full all-target suite and formatting check pass.

**Accepted for this documented scope.** Schema V2 CLI migration remains out of scope and must not be inferred from the presence of the Schema V2 library builder.
