# Development Checkpoints

**Purpose:** Maintainer-facing, append-only project handoff record for live Guardian development. Add a new dated checkpoint when a meaningful branch, commit, verification, review, merge, or release-gate state changes. Do not replace historical results with newer ones; retain exact commit identities and label unverified items explicitly.

**Important boundary:** This is a manually maintained repository document. It is not a Guardian runtime checkpoint, durable agent memory, audit log, tamper-resistant evidence store, or SOC 2 control by itself.

## Current resume checkpoint — 2026-12-14

### Mainline and synchronization

- Repository: `gd2bk1ng/syntra_guardian`.
- Current remote `main`: `fd5add933a629312aec7d0fa0219f859e4fa680e`.
- Local `main` branch ref on `local workstation` was advanced by fast-forward from `52ebdcdae7ad5b8e9ff7146f8439ddbe67b86150` to the exact `origin/main` SHA above. The old local ref was 48 commits behind and had no local-only commits.
- `main` is protected. Do not push directly to it; continue through isolated, reviewable branches and pull requests.
- PR #71, `ci: lock Clippy dependency resolution`, is merged. Its merge commit is `ea8cb4ea629f9e3063abfb6e7fab14ec56f264a9`; Guardian CI and CodeQL passed on exact head `a8df5341ca9dab9dc226df10ba3e0ef1f22b2fda`. The current `main` is 26 commits ahead of that merge and contains it.
- PR #34, Phase A engineering contracts, is merged. Its accepted scope is design-only and permits the narrowly bounded in-process Phase B experiment; it does not grant production authority.

### Phase B parent plan — PR #35

- PR: [#35](https://github.com/gd2bk1ng/syntra_guardian/pull/35), `docs: plan host-side capability coordinator prototype`.
- State: **OPEN / READY FOR REVIEW**; not merged.
- Branch: `architecture/phase-b-capability-coordinator-plan`.
- Latest pushed head at this checkpoint: `e4aa9c6e36d33e6b6e01b74fda22748a4a4e00b0`.
- Base: `main` at `fd5add933a629312aec7d0fa0219f859e4fa680e`.
- The Codex P2 review finding about settlement-evidence failure was addressed and its review thread resolved. The plan now requires a required settlement-event append failure to transition the affected reservation to `ConsumedOutcomeUnknown`, consume the reserved budget without refund, poison the coordinator, and deny all subsequent issue/revoke/reserve/settle operations even if accounting otherwise appears consistent. The in-memory prototype has no recovery path; production reconciliation requires a separate design and approval.
- Hosted Guardian CI, CodeQL Rust/Actions, and Rust 1.88 MSRV checks on `e4aa9c6e36d33e6b6e01b74fda22748a4a4e00b0` were **IN PROGRESS** when this checkpoint was written. Do not merge until the required checks are completed successfully and the exact head is reverified.

### Phase B test-only coordinator — PR #36

- PR: [#36](https://github.com/gd2bk1ng/syntra_guardian/pull/36), `feat(agent): prototype isolated capability coordinator`.
- State: **OPEN / DRAFT / STACKED ON PR #35**; not merged.
- Remote head branch: `implementation/phase-b-capability-coordinator`.
- Latest pushed head: `b8390477031bf8608ebd92d513d98ab138c8fa60`.
- The PR remains deliberately test-only (`#[cfg(test)]`) and disconnected from production CLI and all real adapters. It does not access the repository filesystem, execute processes/build scripts, make network/GitHub/model calls, load credentials, persist grants, or perform repository writes, commits, pushes, reviews, merges, releases, or deployments.
- Portable path validation is deliberately restrictive: at most 256 allowed paths and 128 KiB total path bytes; each path is at most 512 bytes, with at most 32 components and 128 bytes per component. The namespace is ASCII-only, `/`-separated, exact-spelling allowlisted, and rejects dot/parent/empty components, traversal and separator ambiguity, case-fold collisions in any prefix, Windows-invalid characters/device names, `.git`, trailing dot/space, and overlong paths. No filesystem path is opened.
- A regression test now verifies that after settlement-evidence append failure, the reservation is conservatively consumed as outcome unknown and the poisoned coordinator rejects subsequent reserve, revoke, and issue operations.
- Exact-head local verification on `b8390477031bf8608ebd92d513d98ab138c8fa60`: `cargo fmt --all -- --check` **PASS**; `cargo check --all-targets --locked` **PASS**; `cargo test --all-targets --locked` **PASS** (129 tests, zero failures: 72 library, 34 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- Hosted checks for this exact PR #36 head had not yet appeared in the check-runs API when this checkpoint was written: **UNVERIFIED / PENDING**.
- The parent plan branch has since advanced beyond PR #36's recorded base SHA. Once PR #35 merges, rebase PR #36 onto the resulting `main`, change its base to `main`, rerun all local gates on the exact rebased head, push with a lease, and wait for exact-head hosted checks. Keep PR #36 draft until the parent is merged and all acceptance/review gates are complete.

### Local rig preservation

- The primary working directory `~/syntra_guardian` remains on `docs/g3-4-installation-packaging` at `188cb7107de1345e62d4669d26aaa6775ba0ad69`; it was not switched or reset.
- These six untracked G3 evidence roots remain present and untouched: `.g3-resource-repeat-current`, `g3-incomplete-input-20261206-060317/`, `g3-live-reviews-20261206-054250/`, `g3-patch-budget-20261206-063220/`, `g3-repeat-20261206-055544/`, and `g3-resource-repeat-20261206-074514/`.
- Other existing review and documentation worktrees were inspected and left intact. The `docs/g3-4-control-reconciliation` and `docs/pr73-branch-inventory-correction` worktrees were clean at their recorded heads; no worktree, local evidence directory, or remote branch was deleted.

### Release and compliance limitations

- G3.4 remains **IN PROGRESS**. The roadmap's outstanding items still include a current-main SHA-256 trusted-mode smoke test, Debian 13 Trixie install/update/removal validation, repository-level security-setting verification, approval and operation of SOC 2 readiness controls, an explicit third-party license policy/enforcement, and evidence-based historical branch disposition. A pre-release SBOM, license inventory, checksums, artifact/tag signing, and build provenance/attestation are also required before the first tagged release.
- `docs/SOC2_READINESS_REGISTER.md` is readiness planning only. It is not an approved operating-control framework, SOC 2 report, certification, or evidence of operating effectiveness.
- G4 remains the planned local read-only dashboard and must wait for G3.4 release gates. The dashboard must not become a second review engine or authority surface.

## Next verified actions

1. Re-check PR #35's exact-head Guardian CI, CodeQL Rust/Actions, and Rust 1.88 MSRV results. Merge only when all required checks are successful and the review finding remains resolved.
2. Rebase PR #36 onto the resulting protected `main`; update the PR base to `main`; confirm the diff contains only the intended test-only coordinator and checkpoint documentation.
3. Repeat formatting, locked check, locked tests, strict locked Clippy, and diff checks on the exact rebased PR #36 head. Push with an expected-head lease and verify the remote SHA matches local.
4. Review the coordinator file-by-file against the Phase A/Phase B contracts, record any finding before expanding scope, and keep the PR draft until all parent/implementation gates pass.
5. Continue G3.4 operational/release gates as separately evidenced work. Do not treat the Phase B test prototype as shipped Guardian functionality.


## Incremental checkpoint — 2026-12-14: Phase B parent merged; child rebased

### Phase B plan PR #35

- PR #35 was merged by rebase after every required exact-head check succeeded on plan head `e4aa9c6e36d33e6b6e01b74fda22748a4a4e00b0`: Guardian Format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions all **PASS**.
- The settlement-evidence P2 review finding is resolved. The merged contract requires `ConsumedOutcomeUnknown`, no budget refund, coordinator poisoning, and denial of every later issue/revoke/reserve/settle operation after a settlement-evidence append failure, even if accounting appears consistent.
- Merge commit and new protected `main`: `19c1bed9b2a1f3f70e47ab12cf902efed9cb21e2`.
- Post-merge checks on this commit: Guardian CI **PASS** (Format/check/test/Clippy and Rust 1.88 MSRV); CodeQL Actions **PASS**; CodeQL Rust was still **IN PROGRESS** at this checkpoint. Do not report post-merge CodeQL as complete until its exact check-run conclusion is successful.

### Phase B implementation PR #36

- PR #36 remains **OPEN / DRAFT**. It is deliberately a `#[cfg(test)]` in-process prototype with no production CLI, filesystem, process, network, credential, model, persistence, or real side-effect adapter integration.
- Its local worktree branch `review/pr36-portable-paths` has been rebased to the merged parent baseline. Exact merge base is current `main` `19c1bed9b2a1f3f70e47ab12cf902efed9cb21e2`.
- Latest exact source/test commit: `3fedb9fade6ea51bfed037d69cca5779f4540074` (`feat(agent): bound coordinator metadata fields`). The path-hardening and settlement-evidence regression commits are included in its history.
- The PR diff against current `main` is limited to four paths: `src/agent_capability.rs`, `src/lib.rs`, `docs/DEVELOPMENT_CHECKPOINTS.md`, and `docs/ROADMAP.md`. The PR #35 design document and Phase A/ADR files are already on `main` and are not duplicated in the child diff.
- Portable path grammar: maximum 256 allowed paths, 128 KiB aggregate path bytes, 512 bytes per path, 32 components, 128 bytes per component; ASCII-only slash-separated paths, exact allowlist spelling, no empty/dot/parent components, case-fold prefix collisions, Windows-invalid characters/device names, `.git`, trailing dot/space, or overlong paths.
- Added metadata bounds: event/task/subject identifiers at 128 bytes; canonical `owner/repository` names at 256 bytes total; `refs/heads/` refs at 512 bytes; policy digests at 128 bytes. Authorization metadata is validated before grant insertion, and matching request metadata is validated before reservation. Adversarial tests confirm oversized values create neither grants nor reservations.
- Settlement-evidence append failure is tested to consume the affected reservation as outcome unknown, poison the ledger, and deny future reserve, revoke, and issue attempts.
- Exact local verification on rebased source/test head `3fedb9fade6ea51bfed037d69cca5779f4540074`: `cargo fmt --all -- --check` **PASS**; `cargo check --all-targets --locked` **PASS**; `cargo test --all-targets --locked` **PASS** (202 tests: 95 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review engine, 6 trust boundary; zero failures); `cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check origin/main...HEAD` and worktree `git diff --check` **PASS**.
- At the time of this note, GitHub PR #36 still points to its prior remote head `8a515255d09ca33ef8eec09140a898c7f9f8715f` and old stacked base. The rebased local branch must be pushed with a force-with-lease against that exact old remote head; then update PR #36's base to `main` and verify the remote head and exact-head hosted checks. Keep it draft until all gates/review are complete.

### Preserved downstream Phase B stack

- PRs #37–#45 remain open drafts and were not modified in this checkpoint. They are stacked sequentially: #37 on #36, #38 on #37, #39 on #38, #40 on #39, #41 on #40, #42 on #41, #43 on #42, #44 on #43, and #45 on #44.
- Their recorded heads and base SHAs are preserved on GitHub and in local review worktrees. Do not merge or mass-rebase them out of order. After #36 is accepted/merged, rebase each successor in dependency order, verify its unique patch and security boundaries, run exact-head local/hosted checks, and update the PR base to its new parent only after successful rebase.

### Immediate next actions

1. Push the rebased PR #36 branch using a lease against prior remote head `8a515255d09ca33ef8eec09140a898c7f9f8715f`; verify GitHub reports the exact local head.
2. Update PR #36's base from the obsolete parent branch to `main`; verify only the four intended files appear in the PR diff.
3. Poll post-merge CodeQL Rust for commit `19c1bed9b2a1f3f70e47ab12cf902efed9cb21e2` and exact-head CI/CodeQL/MSRV for PR #36. Any cancelled/neutral/queued/in-progress result remains unverified, not a pass.
4. Keep PR #36 draft and continue file-by-file review before marking it ready or merging.
5. Continue G3.4 release gates independently; the pending operational/assurance items recorded in the prior checkpoint remain open. G4 dashboard work remains gated on G3.4 release readiness.


## Verification update — exact PR #36 remote head 812ab0e — 2026-12-14

- Exact tested commit: `812ab0e287b9a54063bb5abd408d4b2fc6969361`.
- Exact merge base: `main` at `19c1bed9b2a1f3f70e47ab12cf902efed9cb21e2`.
- PR #36 remains **OPEN / DRAFT** with base `main`; GitHub reported the PR as mergeable/clean and no unresolved review threads at this checkpoint.
- Local exact-head verification on this pushed commit: `cargo fmt --all -- --check` **PASS**; `cargo check --all-targets --locked` **PASS**; `cargo test --all-targets --locked` **PASS** (211 tests, zero failures: 104 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check origin/main...HEAD` **PASS**; Markdown relative-link validation **PASS** (20 files).
- Exact-head hosted checks on `812ab0e287b9a54063bb5abd408d4b2fc6969361`: Guardian `Format, check, test, clippy` **PASS**; Rust 1.88 MSRV **PASS**; CodeQL Rust **PASS**; CodeQL Actions **PASS**; CodeQL aggregate **SUCCESS**; `.github/dependabot.yml` workflow check **SUCCESS**.
- Main post-merge checks on `19c1bed9b2a1f3f70e47ab12cf902efed9cb21e2` are all **PASS**: Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions.
- The latest source includes the metadata limits introduced in commit `3fedb9fade6ea51bfed037d69cca5779f4540074`: identifiers/event references 128 bytes, repository names 256 bytes total with exact `owner/repository` form, branch refs 512 bytes, and policy digests 128 bytes. Tests reject oversized authorization metadata before grant insertion and oversized request metadata before reservation.
- The previously recorded 202-test result refers to an earlier exact-head run. The 211-test count above supersedes it for remote head `812ab0e`; historical checkpoints remain unchanged.
- Keep PR #36 draft pending the file-by-file review and downstream hardening slices. Its current test-only boundary and all durability/security limitations remain unchanged.


## Current-main rebase and local verification — 2026-12-22

- Maintainer-directed continuation after the PR #36–#45 source/design review and acceptance-register publication. This checkpoint covers PR #36 only; it does not accept production authorization or close B0.
- PR #36 remote head before rebase: `9836e61c12f4eca4fca6442c030349cba3fa6d64`; recorded fork point: `a2622865fdb56a6eda9d36a6aedcd12185c4337c`.
- Rebased all 22 PR-specific commits onto the independently read-back current `main` commit `f5fb40207c63b106eae6d03ae76f3ba911806921`. The rebase completed without conflicts. The resulting source/test checkpoint before this documentation append is `25b81b326a75a2674c93380e2a421a03b5373280`.
- The mainline had advanced 63 commits from the old fork point. Its intervening delta includes Cargo.toml/Cargo.lock and CI/license-workflow changes as well as documentation; the local verification below therefore used the current locked dependency graph rather than relying on historical PR checks.
- The rebased PR-specific diff remains limited to four paths: `src/agent_capability.rs`, `src/lib.rs`, `docs/DEVELOPMENT_CHECKPOINTS.md`, and `docs/ROADMAP.md`. `src/lib.rs` continues to gate `agent_capability` under `#[cfg(test)]`; it remains absent from production library/CLI builds.
- Current-main local verification on the rebased tree: `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (205 tests, zero failures: 95 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- The tests used the current mainline lockfile and current Guardian source; the build reused the existing target directory and was limited to two Cargo jobs. Hosted checks for the new pushed head have not yet been run and are **PENDING / UNVERIFIED**.
- Before changing GitHub, exact PR #36 metadata still identified remote head `9836e61...`; no remote branch was changed by the local rebase. The rebased branch remains isolated in its dedicated worktree until its checkpoint commit is created and exact-head checks are completed.
- Production limitations remain unchanged: the coordinator is an in-process test prototype, not a security boundary; no authenticated human approval, durable/cross-process replay protection, complete operation/evidence binding, adapter-owned pre-start proof, bounded durable retention, or production side-effect adapter is provided. B1–B4 and B6–B8 remain open; B5 reserved-counter underflow is addressed by descendant PR #38, while unbounded state remains open. Slice B / SyntraKey B0 remains PARTIAL / BLOCKED.
## Incremental checkpoint — 2026-12-14: PR #36 hosted gates and PR #37 rebase

### PR #36 exact-head hosted verification

- PR #36 remains **OPEN / DRAFT**, branch `implementation/phase-b-capability-coordinator`, head `812ab0e287b9a54063bb5abd408d4b2fc6969361`, base `main` at `19c1bed9b2a1f3f70e47ab12cf902efed9cb21e2`.
- All exact-head required hosted checks are now **PASS**: Guardian Format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions. The CodeQL Rust job completed successfully; no cancelled or in-progress result is being counted as a pass.
- Exact local gates remain as recorded above: 202 tests, zero failures, plus format, locked check, strict locked Clippy, and diff checks. The last source/test commit is `3fedb9fade6ea51bfed037d69cca5779f4540074`; `812ab0e` is a documentation-only follow-up.
- No PR review submissions or inline review threads were present at the time of this checkpoint. The PR remains draft pending a coordinated final review of the full dependency stack and explicit maintainer decision; no production capability or side-effect authority is enabled.

### PR #37 hardening branch rebased and locally verified

- PR #37 `test(agent): harden capability coordinator invariants` was previously based on PR #36's original parent commit `19ee2af1197d12a91fb6ec203d9732b1f0ff3616`. The correct recorded old base was used to replay only its seven PR-specific commits onto the updated PR #36 head `812ab0e287b9a54063bb5abd408d4b2fc6969361`.
- The rebase completed without conflicts. New local head: `10b7d100bb327152b60192b4b5246c56c7aa43b8`; merge base exactly equals the updated PR #36 head.
- The PR #37 unique patch remains limited to `src/agent_capability.rs` and `docs/PHASE_B_CAPABILITY_TRACEABILITY.md` (40 lines). The traceability document maps the coordinator's contracts, state transitions, authorization inputs, budget effects, evidence/failure semantics, and adversarial tests.
- Additional hardening covers forged/unknown/stale-generation handle rejection, mutex-poisoning fail-closed behavior, accounting invariants for released/completed/unknown outcomes, and monotonic rejection-evidence sequencing under contention. The implementation remains test-only and disconnected from production CLI and real adapters.
- Exact local verification on `10b7d100bb327152b60192b4b5246c56c7aa43b8`: `git diff --check` **PASS**; `cargo fmt --all -- --check` **PASS**; `cargo check --all-targets --locked` **PASS**; `cargo test --all-targets --locked` **PASS** (206 tests: 99 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary; zero failures); `cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**.
- The local rebased branch is not yet pushed at this checkpoint. Remote PR #37 remains at original head `8589314f17ed8bd30b2270714e6517cdf4263c32`, with its base branch ref now resolving to PR #36 head `812ab0e...`.

### Preserved successors and immediate handoff

- PRs #38–#45 remain open drafts and were not modified. Their previously recorded exact heads and sequential parent relationships remain preserved. No refs or worktrees were deleted.
- Next actions: (1) commit this checkpoint, push PR #37 with a lease against exact remote head `8589314...`, verify remote SHA, (2) confirm PR #37 base resolves to `812ab0e...`, verify exact PR diff and hosted checks, (3) rebase PR #38 onto the new PR #37 head using recorded old base `8589314...`, then proceed sequentially through #45.
- Continue keeping all capability-coordinator work test-only. Do not merge PR #36/#37 or advance later design/implementation gates solely because CI passes. Complete file-by-file review and keep all unresolved authorization, durability, operational, and security limitations visible.


## Current-main alignment and local verification — PR #37 — 2026-12-22

- Parent PR #36 was merged after exact-head local and hosted verification. Its GitHub rebase-merge commit is current `main` at `e6f40b414249e893421ae33b21cb534affdf41e6`.
- PR #37's prior remote head before this rebase remained `f536131dd74560f577031723491362af4b6d0a81`; its former base was PR #36 branch head `9836e61c12f4eca4fca6442c030349cba3fa6d64`.
- Rebased PR #37's eight PR-specific commits first onto the verified PR #36 branch checkpoint and then onto the exact post-merge `main` commit `e6f40b414249e893421ae33b21cb534affdf41e6`. The append-only checkpoint conflict was resolved by retaining both the new PR #36 current-main verification record and the full historical PR #37/PR #36 checkpoint entry. No source conflict occurred and no historical entry was discarded.
- Exact source/test tree before this documentation-only append: `d89111275fd0437706fa72470c59ccb698437370`; exact merge base: `e6f40b414249e893421ae33b21cb534affdf41e6`.
- Unique PR #37 patch is three paths: `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and append-only `docs/DEVELOPMENT_CHECKPOINTS.md`. No merge markers remain; `git diff --check` passed. The parent keeps the test-only `#[cfg(test)]` module boundary.
- Local current-main verification on the rebased source/test tree: `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (209 tests, zero failures: 99 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- These checks validate the isolated, test-only prototype and traceability mapping. The mutex is process-local; evidence remains in memory; the coordinator still does not authenticate human approval, survive restart, bind the complete request through the evidence chain, or provide adapter-owned start proof. No production authority is enabled. B1–B4 and B6–B8 remain open; bounded durable state is still required under B5. B0 remains PARTIAL / BLOCKED.
- This is a local checkpoint only; the new remote head and fresh hosted CI/CodeQL/license-policy results remain **PENDING / UNVERIFIED** until pushed and read back from GitHub.


## PR #37 main-target synchronization — 2026-12-22

- PR #37 has been retargeted from the merged PR #36 branch to `main`; GitHub read-back confirms the base SHA is `e6f40b414249e893421ae33b21cb534affdf41e6`, the exact PR #36 rebase-merge commit.
- The verified PR #37 source/test tree remains `d89111275fd0437706fa72470c59ccb698437370`, parent-aligned to that merge commit. Local formatting, locked check, 209 tests, strict all-feature Clippy and diff validation passed as recorded immediately above.
- The PR was marked ready for review after local validation. The base-retarget operation did not create fresh Guardian CI/CodeQL/license-policy workflow runs for the current head; previous-head results are not being carried forward. This documentation-only synchronization commit is pushed after the base change to request fresh exact-head hosted validation.
- PR #37 remains open and unmerged pending the new exact-head hosted checks and post-merge validation of PR #36's mainline commit. Production authorization and durability acceptance gates remain open.
## Incremental checkpoint — 2026-12-14: PR #38 counter-exhaustion rebase

### PR #37 hosted status and PR #38 branch

- PR #37 branch `implementation/phase-b-capability-hardening` is synchronized at `18279d9e48eb2f1507cb52819b2854aba09ace1f`, based on PR #36 `812ab0e...`.
- Hosted Guardian CI (format/check/test/Clippy) **PASS**, Rust 1.88 MSRV **PASS**, and CodeQL Actions **PASS** on exact head `18279d9`. CodeQL Rust remained **IN PROGRESS** at this checkpoint; do not treat the PR as fully hosted-verified until it completes successfully.
- PR #38 `test(agent): cover capability coordinator counter exhaustion` was replayed using its recorded old base `8589314f17ed8bd30b2270714e6517cdf4263c32` onto new PR #37 head `18279d9...`. The three PR-specific commits replayed cleanly.
- New PR #38 local head: `695c10866f83ba38334ec9c328fbb0c4af85be30`; merge base exactly equals updated PR #37 `18279d9...`.
- Unique PR #38 patch is one file only: `src/agent_capability.rs`, adding 165 lines of counter-exhaustion tests. It covers grant-ID exhaustion, evidence-sequence exhaustion during issuance/revocation/settlement, and reservation identifier/sequence exhaustion with no partial reservation, false settlement, or budget refund.
- Exact local verification on `695c10866f83ba38334ec9c328fbb0c4af85be30`: `git diff --check` **PASS**; `cargo fmt --all -- --check` **PASS**; `cargo check --all-targets --locked` **PASS**; `cargo test --all-targets --locked` **PASS** (211 tests: 104 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary; zero failures); `cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**.
- PR #38 is still open/draft at original remote head `d6600f04a0e30ba2ac9d5c0dad826bb36ce38592`; its GitHub base branch has already advanced to the current PR #37 head `18279d9...`. The rebased local branch must still be committed with this checkpoint and pushed via a lease against that exact old remote head, followed by exact SHA/base verification and fresh hosted checks.

### PR #39 preview (not yet rebased)

- PR #39 `feat(agent): enforce one-time authorization consumption` remains open/draft and has not been changed. Its old parent/base SHA is PR #38's original head `d6600f04a0e30ba2ac9d5c0dad826bb36ce38592`.
- Its unique changes add process-local exactly-once authorization-event consumption, bind grant evidence to event ID/digest, preflight grant/evidence counters, preserve retryability when the evidence append fails before grant issuance, and cover exact/different-digest replay plus concurrent issuance. The separate doc states that this does not authenticate a human, prove what was displayed/approved, or survive process restart.
- Its original review worktree `/tmp/syntra-guardian-pr39-auth-review` remains untouched. Use a separate `/tmp/syntra-guardian-pr39-rebased` worktree after PR #38 is pushed, replaying only commits since recorded base `d6600f...` onto the new PR #38 head.

### Next actions

1. Commit this checkpoint and push PR #38 with a lease against old remote head `d6600f04a0e30ba2ac9d5c0dad826bb36ce38592`; confirm local/remote exact SHA and PR base SHA.
2. Wait for fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions on PR #38; any queued, in-progress, neutral, cancelled, or absent result is not a pass.
3. Poll PR #37 CodeQL Rust; only when success is recorded are all required hosted gates on #37 complete.
4. Rebase PR #39 using its recorded old base and only after #38's new branch head is fixed; continue sequentially through PR #45.
5. Keep the entire Phase B stack draft pending final file-by-file review and explicit gate approval. The coordinator remains a test-only prototype with no production adapters, persistence, or real side-effect authority.


## Incremental checkpoint — 2026-12-14: PR #38 settlement accounting overflow hardening

### Finding and implementation

- PR #38 was previously rebased onto PR #37 head `18279d9e48eb2f1507cb52819b2854aba09ace1f`; its previous remote head was `13b5401ee36de303edcbc8ed0d41d1cdf0eefe42`.
- File-by-file review of `settle_reservation` identified an atomicity gap: `add_usage` and the per-operation spent counter could fail/overflow after reservation state and reserved accounting had already been mutated. In the evidence-append failure path, that could leave the ledger unpoisoned or partially settled even though the outcome was unknown.
- Source/test commit: `8489058640d7d3babf0081855eb5659995c8ac28` (`fix(agent): preflight settlement accounting atomically`). Unique source change: `src/agent_capability.rs` only.
- Normal consumed settlement now preflights aggregate spent usage and per-operation spent count before appending settlement evidence or mutating reservation/grant state. Counter exhaustion poisons the ledger and leaves the reservation, reserved budgets, spent counters, evidence sequence, and evidence log unchanged.
- When settlement evidence append fails, the fallback preflights the unknown-outcome accounting before mutation. If any spent counter cannot represent the consumed outcome, the ledger is poisoned and the reservation remains reserved with no refund or partial accounting. If accounting is representable, the reservation is conservatively marked `ConsumedOutcomeUnknown`, reserved usage moves to spent, and the ledger is poisoned.
- Added two adversarial tests covering both aggregate usage overflow and per-operation counter overflow: one for ordinary settlement and one combined with evidence-append failure. Existing evidence-failure, sequence-exhaustion, and accounting-invariant tests remain intact.
- No public API, dependency, workflow, credential, persistence, filesystem/process/network/GitHub/model adapter, production integration, or real side-effect authority was added. The coordinator remains test-only.

### Exact local verification

- Exact source/test head: `8489058640d7d3babf0081855eb5659995c8ac28`; exact base: PR #37 `18279d9e48eb2f1507cb52819b2854aba09ace1f`.
- `cargo fmt --all -- --check` **PASS**. An initial check found a formatting-only difference; `cargo fmt --all` was applied and the check rerun successfully.
- `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**.
- `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (213 tests: 106 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary; zero failures).
- `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**.
- `git diff --check` **PASS**.

### Remote handoff and downstream preservation

- This source/test head is local only at this checkpoint. PR #38's remote branch still points to `13b5401ee36de303edcbc8ed0d41d1cdf0eefe42`; push must use a force-with-lease against that exact old head and verify the remote read-back equals the final local checkpoint commit.
- Append-only checkpoint documentation is included in the same PR update. PR #38 remains **DRAFT** until fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and review gates pass.
- PR #39 and descendants #40–#45 remain untouched. Their recorded old bases and worktrees must be preserved. Rebase them sequentially only after PR #38's new remote head is fixed; wait for the currently running PR #45 exact-head checks to finish before invalidating that head through downstream rebases.
- No PR is marked ready or merged by this checkpoint. The full Phase B stack remains test-only/design-only and all separate authentication, durability, SyntraKey, production-integration, and SOC 2 gates remain outstanding.


## Incremental checkpoint — 2026-12-14: PR #38 traceability matrix synchronized

- Updated `docs/PHASE_B_CAPABILITY_TRACEABILITY.md` to describe the new settlement counter preflight, evidence-append failure fallback, and fail-closed no-partial-mutation behavior introduced at source/test head `8489058640d7d3babf0081855eb5659995c8ac28`.
- The matrix now links both new settlement overflow tests and accurately records the remaining test-coverage gap: maximum-value cases for aggregate spent operations, output bytes, and execution units remain open. The implementation preflights all four aggregate dimensions through the shared all-or-nothing `add_usage` helper; current maximum-value tests explicitly exercise input bytes and per-operation spent count.
- Documentation-only synchronization; no Rust source, tests, dependencies, runtime behavior, or authority boundary changed in this checkpoint.
- Validation: `git diff --check` **PASS**; no trailing whitespace. The Rust gates remain those verified on source/test head `8489058640d7d3babf0081855eb5659995c8ac28`; this document-only commit does not change that tested source.
- Fresh hosted checks must be observed on the final pushed PR head. PR #38 remains **DRAFT** and stacked on PR #37.


## Incremental checkpoint — 2026-12-18: PR #38 reserved-counter invariant hardening

### Finding and implementation

- The exact reviewed PR #38 head was `b910a75a32c83611af9cf3d7c2fdd31b1296aefc`, based on PR #37 head `f536131dd74560f577031723491362af4b6d0a81`. File-by-file review found that settlement still used saturating subtraction for aggregate reserved usage and the per-operation reservation count. A missing or undersized reserved counter could therefore be silently converted to zero after the settlement evidence append attempt and falsely marked settled.
- A scoped review comment was recorded on PR #38 against that exact head. The correction was made in an isolated worktree based on the same exact commit; the original root checkout and all pre-existing worktrees/untracked G3 data were left untouched.
- Source/test commit: `2f75871e5c8243af8cbb8c92bf22d6b21f7df429` (`fix(agent): reject reserved counter underflow before settlement`).
- `settle_reservation` now preflights checked subtraction for all four reserved-usage dimensions and requires a present, positive per-operation reserved counter before attempting any settlement evidence append or mutating reservation/grant state. Any missing/insufficient value poisons the ledger and returns `LedgerUnavailable`, preserving the reservation, reserved/spent counters, evidence sequence, and evidence log.
- The same reserved-side preflight applies before either the ordinary settlement path or the evidence-append-failure path. The latter still consumes an unknown outcome conservatively only when all unknown-outcome spent counters can be represented; otherwise it poisons and retains the reservation without partial mutation or refund.
- Replaced the saturating reservation decrement helpers with a pure checked-subtraction helper. No `saturating_sub`, `subtract_usage`, or silent `decrement` remains in `src/agent_capability.rs`.
- Added adversarial tests for underflow of each aggregate reserved dimension and for missing/zero per-operation reservation counters. The per-operation tests also configure an evidence append failure and assert the invariant failure is caught before append is attempted.
- Updated `docs/PHASE_B_CAPABILITY_TRACEABILITY.md` to map the checked reserved-side preflight and new adversarial tests to the settlement transitions.
- Scope remains test-only under `cfg(test)`. No public API, dependency, production CLI integration, persistent store, credential handling, filesystem/process/network/GitHub/model adapter, repository side effect, or SOC 2 claim was added.

### Exact local verification on source/test commit `2f75871e5c8243af8cbb8c92bf22d6b21f7df429`

- `cargo fmt --all -- --check` — **PASS**.
- `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` — **PASS**.
- `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` — **PASS**, 218 tests, zero failures: 108 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, and 6 trust-boundary.
- `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` — **PASS**.
- `git diff --check` — **PASS**.

### Remote handoff and preserved successors

- This source/test change is local only at this checkpoint. Before updating PR #38, verify its remote branch still has exact old head `b910a75a32c83611af9cf3d7c2fdd31b1296aefc`; then push the final docs-synchronized head with an explicit lease or safe fast-forward and read the ref back.
- PR #38 remains **OPEN / DRAFT**. Its fresh hosted Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and review gates must pass on the final pushed head.
- PR #39–#45 remain untouched. After PR #38's new remote head is fixed, rebase the successors sequentially using their exact recorded old bases, one at a time, and verify each head/base/check set before moving to the next. Do not merge, mark ready, or grant real side-effect authority from this checkpoint.
- The PR #38 reserved-accounting finding is addressed in the local source/test commit, but PR #38 and the full Phase B stack remain **not technically accepted** pending full stack review and all separate authentication, durability, recovery, SyntraKey, and independent-review gates.


## PR #38 current-parent rebase and local verification — 2026-12-22

- PR #37's current pushed head is `3778b0d74dc1276c97011b257379b2470ee340f0`, parent-aligned to main after PR #36 merged at `e6f40b414249e893421ae33b21cb534affdf41e6`.
- PR #38's prior remote head was `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`; its prior base was PR #37 at `f536131dd74560f577031723491362af4b6d0a81`.
- Rebased PR #38's nine PR-specific commits onto PR #37's exact current head `3778b0d74dc1276c97011b257379b2470ee340f0`. The append-only checkpoint conflict was resolved by preserving both the complete PR #37 current-main verification entry and the historical PR #38 rebase checkpoint. No source conflict occurred and no historical checkpoint was discarded.
- Exact source/test tree before this documentation-only append: `cdc091bd74b3d12c17b69591e0a32d22fa39a66e`; exact merge base: `3778b0d74dc1276c97011b257379b2470ee340f0`.
- Unique PR #38 patch remains limited to `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and `docs/DEVELOPMENT_CHECKPOINTS.md`. The source explicitly preflights all reserved usage dimensions with `checked_sub_usage` and the per-operation reserved count with checked subtraction before evidence append or state mutation. Missing/zero/insufficient reserved counters poison and fail closed. The evidence-append-failure/unknown-outcome path also preflights conservative spent accounting before mutation.
- Local verification on the rebased source/test tree: `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (218 tests, zero failures: 108 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- B5's reserved-counter underflow requirement is addressed at this checkpoint. The separate unbounded-state, retention, quotas and durable-service requirement remains open. This remains a test-only prototype with no authenticated human approval, durable replay protection or production side-effect authority.
- This is a local checkpoint only. The pushed PR #38 head and exact-head hosted Guardian CI, CodeQL and third-party license-policy checks remain **PENDING / UNVERIFIED**.


## PR #38 parent-head synchronization after PR #37 update — 2026-12-22

- PR #37 received a documentation-only main-target synchronization commit and its current pushed head is now `588f3181a6bb3c9c73b9683b06638b91d128b25e`, still based on main `e6f40b414249e893421ae33b21cb534affdf41e6`.
- PR #38 was replayed onto that exact PR #37 head. Its current unique patch remains limited to the same three intended paths. The parent update changed only the append-only checkpoint log: Git blob IDs for `src/agent_capability.rs`, `src/lib.rs`, `src/main.rs`, `Cargo.toml`, and `Cargo.lock` are identical before and after this final parent alignment.
- Therefore the immediately preceding 218-test local verification remains applicable to the unchanged source/build inputs; `git diff --check` was rerun after the parent-only documentation replay and **PASS**. Fresh hosted validation is still required for the exact newly pushed PR #38 head.


## PR #38 post-merge mainline rebase — 2026-12-22

- PR #37 was merged by rebase; the exact new main tip is `8e460eddd072afc86a57dc3407d244b920a4c0ce`.
- PR #38 was rebased from its former PR #37 parent head `588f3181a6bb3c9c73b9683b06638b91d128b25e` onto that exact merged main commit. The rebase completed without conflicts. Its unique patch remains three paths: `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and `docs/DEVELOPMENT_CHECKPOINTS.md`.
- The file tree before this log-only entry is identical to PR #38's previously locally validated tree `6aeb131be6ac776fd1b7176ba23f7dd95141027a`; `git diff 6aeb131..HEAD` was empty, and `git diff --check` passed. All Cargo inputs and Rust source blobs are identical, so the 218-test, format, locked-check, strict-Clippy result remains applicable without another full rebuild.
- PR #38 must target `main` at `8e460ed...` now that PR #37 is merged. Fresh exact-head hosted checks will be required after the post-retarget branch push; previous-head checks are not carried forward.


## PR #38 main-target synchronization — 2026-12-22

- GitHub PR #38 base has now been retargeted from PR #37's retired branch to `main`; API read-back confirms base commit `8e460eddd072afc86a57dc3407d244b920a4c0ce`.
- The current branch is pushed after this base change to request a fresh `pull_request` synchronization run against `main`. The new exact-head hosted checks, not the earlier stacked-parent checks, determine acceptance.
- PR #38 remains open/ready for review, with its three-path test-only diff and B5 reserved-counter underflow correction. Unbounded state, durable persistence/replay, authenticated approval, production adapter and SyntraKey B0 gates remain open.
## Incremental checkpoint — 2026-12-14: PR #39 authorization-consumption rebase

### Hosted stack status

- PR #37 exact head `18279d9e48eb2f1507cb52819b2854aba09ace1f` now has all required hosted checks **PASS**: Guardian CI (format/check/test/Clippy), Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions.
- PR #38 exact head `13b5401ee36de303edcbc8ed0d41d1cdf0eefe42` has Guardian CI, Rust 1.88 MSRV, and CodeQL Actions **PASS**; CodeQL Rust was still **IN PROGRESS** at this checkpoint. It is not fully hosted-verified until that job succeeds.

### PR #39 rebase and local verification

- PR #39 `feat(agent): enforce one-time authorization consumption` was replayed from its recorded old base `d6600f04a0e30ba2ac9d5c0dad826bb36ce38592` onto the updated PR #38 head `13b5401ee36de303edcbc8ed0d41d1cdf0eefe42`. All ten PR-specific commits replayed cleanly.
- New local PR #39 head: `849674ae9816ba7d38fd3427207af2b42e605c82`; merge base exactly equals PR #38 head `13b5401...`.
- Unique patch remains three intended files: `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and `docs/PHASE_B_ONE_TIME_AUTHORIZATION.md`. The change adds process-local one-time authorization-event consumption, binds grant issuance evidence to event ID and digest, preflights grant/evidence counters, and preserves authorization retryability if evidence append fails before grant insertion.
- Adversarial tests cover exact replay, changed-digest replay, concurrent issuance (only one grant succeeds), evidence failure/retry, and grant/evidence counter preflight. The one-time authorization document explicitly states the input record is trusted host input; this prototype does not authenticate a human, prove scope presentation/approval, or persist event consumption across process restarts. Durable transactional storage, authenticated ingress, and side-effect adapters remain separate approval gates.
- Exact local verification on `849674ae9816ba7d38fd3427207af2b42e605c82`: `git diff --check` **PASS**; `cargo fmt --all -- --check` **PASS**; `cargo check --all-targets --locked` **PASS**; `cargo test --all-targets --locked` **PASS** (214 tests: 107 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary; zero failures); `cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**.
- Remote PR #39 remains at its original head `0aeedcf8804c84c6262afe5f9e20d55f7324e4f2` until the checkpoint is committed and pushed with a lease. Its base branch now resolves to PR #38 new head `13b5401...`.

### Immediate next actions

1. Commit this checkpoint; push PR #39 with a lease against old remote head `0aeedcf...`; verify remote SHA and PR base SHA.
2. Verify fresh exact-head hosted CI/MSRV/CodeQL Rust/Actions on PR #39. Keep draft until all checks/reviews are complete.
3. Rebase PR #40 (design-only authenticated authorization ingress and durable consumption) from its recorded old parent PR #39 head `0aeedcf...` onto the new PR #39 head. Retain its explicit non-implementation boundaries and B0 blockers.
4. Continue PRs #41–#45 in order. Do not turn the proposed WebAuthn, SQLite, virtual authenticator, or SyntraKey design into implementation without the separately specified evidence and explicit approval gates.
5. Keep all Phase B implementation test-only and disconnected from production execution. No filesystem/process/network/model/GitHub operations, credentials, persistence, production grant issuance, repository writes, reviews, commits, pushes, merges, releases, or deployments are enabled by these prototypes.


## Incremental checkpoint — 2026-12-14: PR #39 rebased onto settlement-hardened PR #38

### Parent and rebase reconciliation

- PR #38's updated remote head is `bcd6f3cfc68c21446de5234d704e0db13a3ee22c`, based on PR #37 `18279d9e48eb2f1507cb52819b2854aba09ace1f`.
- PR #39 was rebased from its immediately previous parent head `13b5401ee36de303edcbc8ed0d41d1cdf0eefe42` onto the updated PR #38 head `bcd6f3c...`. The 11 PR-specific commits replayed; no commit was skipped.
- Source conflict resolution preserved both changes: PR #38's preflighted atomic settlement logic and PR #39's authorization-provenance fields. The settlement evidence event retains `grant_id` plus explicit `None` authorization-event fields; no reservation reference to the old mutable borrow was reintroduced.
- The append-only checkpoint conflict was resolved by retaining the PR #38 settlement/traceability entries and the earlier PR #39 authorization-consumption history. No prior checkpoint was deleted or rewritten.
- New local PR #39 head before this checkpoint append: `2dbcbbe4876a7bc10bf92bddb85ba84efe4e8bce`; exact merge base equals PR #38 `bcd6f3c...`.
- Exact Rust source/test head: `ef2ba999541839ea22d2cc8b105d5de0bb6919cd`. The two commits after it change documentation only.

### Scope and verification

- Unique PR #39 patch remains four files: `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, `docs/PHASE_B_ONE_TIME_AUTHORIZATION.md`, and this append-only checkpoint log.
- The authorization prototype still consumes a host-provided authorization event ID/digest exactly once within the in-process ledger, binds the grant evidence to that provenance, rejects exact/different-digest replay, and serializes concurrent attempts. It does not authenticate a human, prove what was presented or approved, or survive process restart.
- PR #38 settlement hardening is inherited: normal consumed settlement preflights aggregate/per-operation spent counters before evidence append/state mutation; evidence failure preflights conservative unknown-outcome accounting and poisons without partial mutation if counters overflow.
- `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (216 tests: 109 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary; zero failures); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- No dependencies, public APIs, production adapters, persistence, credentials, workflows, permissions, filesystem/process/network/model/GitHub operations, repository writes, or real side-effect authority were added.

### Remote handoff and sequencing

- PR #39 remote branch remains at previous head `a69b91a422d8335106fcc10c8d09bd0a020f58d1` until a force-with-lease push is performed and read back. Its base branch now resolves to PR #38's new head `bcd6f3c...`.
- PR #38's final exact-head hosted Guardian CI, Rust 1.88 MSRV, and CodeQL Rust/Actions checks must all complete successfully before pushing/advancing PR #39. At this checkpoint, fresh checks for final PR #38 head `bcd6f3c...` are still running; previous-head passes do not substitute.
- Keep PR #39 **DRAFT**. After PR #38 gates pass, push with a lease against old remote head `a69b91a...`, verify remote SHA and PR base, update the PR description, and poll exact-head hosted checks.
- Then continue sequentially through PRs #40–#45 using each recorded old parent SHA, separate worktrees, exact-base verification, append-only checkpoints, local gates, and force-with-lease pushes. Preserve every original branch/worktree and do not merge or mark ready without separate approval.


## Incremental checkpoint — 2026-12-19: PR #39 rebased onto verified PR #38 hardening

### Parent and rebase provenance

- PR #38 head `3d37744777a7458ae5b1b5f3bec884ed927f9dfa` is verified on the remote branch. Its exact-head hosted checks all completed successfully: Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy.
- PR #39 original remote head was `78bda8c253bbadb3d5701d52df761550989fb035`, with old base `b910a75a32c83611af9cf3d7c2fdd31b1296aefc` (PR #38 before the reserved-counter correction). The remote ref was read back before rebase; the original PR #39 branch and older rebase worktrees were preserved.
- Replayed the 12 PR-specific commits from the exact old base onto PR #38 verified head `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`. Source and tests replayed cleanly. One conflict occurred only in the append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; both the PR #38 reserved-counter checkpoint and the superseded historical PR #39 December 14 checkpoint were retained without dropping either record.
- New rebased PR #39 head before this documentation checkpoint: `6817c4cddd50ec84aed7d99b1587c6c15cac0f7c`; merge base exactly equals PR #38 head `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`; 12 PR-specific commits are present.
- The unique PR #39 patch remains limited to `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, `docs/PHASE_B_ONE_TIME_AUTHORIZATION.md`, and the append-only development checkpoint. No dependency, public API, production authorization path, or adapter was added.

### Scope and review status

- The test-only coordinator consumes an authorization event ID once per in-memory coordinator instance under the same mutex as grant creation. Grant-issued evidence includes the event ID and digest. Replays are rejected even when the caller changes the digest or scope; evidence append and identifier preflight failures leave the event unconsumed.
- Tests cover exact/changed-digest/changed-scope replay, concurrent attempts (exactly one grant succeeds), evidence append failure and safe retry, and grant/evidence counter exhaustion. The PR #38 checked reserved-counter invariant remains present in the rebased source; no `saturating_sub` settlement regression was introduced.
- This prototype still trusts `AuthorizationRecord` as host-created input. It does not authenticate a human, verify a signed approval, prove that an authorization document was presented/approved, or persist consumed IDs across restart. The evidence log and consumed-event map are process-local. Authenticated ingress, durable atomic consumption, crash/restart replay protection, evidence integrity, and all real side-effect adapters remain separate gates.
- The scoped review on PR #41 concerning bidi/invisible text in a future approval display remains open as a future Slice B presentation-integrity requirement; PR #39 does not implement an approval UI.
- The older December 14 PR #39 checkpoint above is retained as historical evidence for the earlier parent/head and earlier test run. This December 19 checkpoint supersedes its branch/base/head/status details.

### Exact local verification

- `cargo fmt --all -- --check` — **PASS**.
- `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` — **PASS**.
- `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` — **PASS**, 221 tests, zero failures: 111 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, and 6 trust-boundary.
- `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` — **PASS**.
- `git diff --check` against the PR #38 parent — **PASS**.

### Remote handoff

- The rebased PR #39 head is local only at this checkpoint. Before pushing, verify remote PR #39 still points to exact old head `78bda8c253bbadb3d5701d52df761550989fb035`; then update with `--force-with-lease` against that exact SHA and read back both remote head and PR base.
- PR #39 must remain **OPEN / DRAFT** pending fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, license checks, and file-by-file review. Do not merge or mark ready.
- After PR #39 is pushed and all required hosted checks pass, rebase PR #40 from its recorded old base PR #39 head `78bda8c...` onto the new PR #39 head. Preserve its design-only/no-runtime-change boundary. Continue the remaining stack sequentially and verify each exact parent/head/check set before advancing.


## PR #39 current-parent rebase and local verification — 2026-12-22

- PR #38's latest pushed head is `6aeb131be6ac776fd1b7176ba23f7dd95141027a`, parent-aligned to current PR #37 head `588f3181a6bb3c9c73b9683b06638b91d128b25e`.
- PR #39's prior remote head was `b6c94ff726ebb3986bc495438cc6e68abe1347f4`; its prior parent/base was PR #38 head `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`.
- Rebased the 13 PR-specific commits onto the exact current PR #38 head `6aeb131be6ac776fd1b7176ba23f7dd95141027a`. The append-only checkpoint conflict was resolved by retaining both the complete current PR #38 entries and the historical PR #39 rebase checkpoint. No source conflict occurred and no dated evidence was discarded.
- Exact source/test tree before this documentation-only append: `6c5889307035598f024639bb68465fdd58806ff8`; exact merge base: `6aeb131be6ac776fd1b7176ba23f7dd95141027a`.
- Unique PR #39 changes are four paths: `src/agent_capability.rs`, `docs/PHASE_B_ONE_TIME_AUTHORIZATION.md`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and `docs/DEVELOPMENT_CHECKPOINTS.md`. Authorization event ID and digest are checked under the coordinator ledger lock; failed grant evidence append leaves the event unconsumed; concurrent replay permits at most one grant. The design remains explicitly in-memory and test-only.
- Local verification on the rebased source/test tree: `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (221 tests, zero failures: 111 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- The `AuthorizationRecord` is trusted host input, not proof of authenticated human approval or exact scope presentation. Consumed-event state and evidence are process-local/in-memory and do not survive restart. Durable transactional replay protection, authenticated ingress, complete adapter-side operation authorization and production side-effect adapters remain unimplemented and blocked.
- This checkpoint is local only. The new pushed PR #39 head and fresh exact-head hosted checks remain **PENDING / UNVERIFIED**.


## PR #39 parent synchronization after PR #38 mainline alignment — 2026-12-22

- PR #38's final pushed head is now `7049aba0c441bf60af17d7c6b71356ffb5c0e684`, based on main after PR #37 merge `8e460eddd072afc86a57dc3407d244b920a4c0ce`.
- PR #39 was replayed onto that exact current parent. Its source/test tree is unchanged from the previously validated tree `6c5889307035598f024639bb68465fdd58806ff8`: Rust source, Cargo.toml, Cargo.lock, and executable/test inputs have identical blob IDs. Only this append-only checkpoint log differs; `git diff --check` **PASS**.
- The prior local verification therefore remains applicable: format, locked all-target check, 221 all-target tests, strict all-feature Clippy, and diff check all passed on the identical source/build tree. Fresh hosted checks are required for the new pushed head.


## PR #39 post-merge mainline rebase and local verification — 2026-12-22

- PR #38 was merged after the exact-head checks and the reserved-counter review correction; its merge commit and current main tip is `c51a5e62e5c76942f89fe4178234f77167de4923`.
- PR #39's prior remote head was `8f3b79a56c90f186f26e2602e63ef3d0dfde8f7d`, formerly based on PR #38 branch head `7049aba0c441bf60af17d7c6b71356ffb5c0e684`.
- Rebased PR #39's 15 unique commits onto exact current main `c51a5e62e5c76942f89fe4178234f77167de4923`; no source conflicts occurred. Exact source/test tree before this documentation-only append: `ed53c32cbdbe7b1e255470ca590ef4e7e56a6b82`.
- Current unique patch: `src/agent_capability.rs`, `docs/PHASE_B_ONE_TIME_AUTHORIZATION.md`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and the append-only checkpoint log. The coordinator remains behind `#[cfg(test)]` and is not reachable from production CLI/runtime.
- Local current-main verification: `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (221 tests, zero failures: 111 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- Rust source and Cargo input blobs were identical to the previously locally verified PR #39 source/test tree, and the full suite was rerun on the rebased checkout regardless. Event ID/digest consumption remains volatile and trusts host-supplied AuthorizationRecord input; no human authentication, scope-presentation proof, restart-safe replay state, durable evidence, or production adapter is present.
- The remote PR must now be retargeted from the merged PR #38 branch to `main` at `c51a5e6...`. A post-retarget synchronization commit and fresh exact-head hosted CI, MSRV, CodeQL and license-policy results are required before merge.


## PR #39 main-target synchronization after #38 merge — 2026-12-22

- GitHub PR #39 has been retargeted from the merged PR #38 head to `main`; API read-back confirms base SHA `c51a5e62e5c76942f89fe4178234f77167de4923`.
- This synchronization commit is intentionally documentation-only and follows the base change to trigger fresh exact-head hosted workflows against main. Prior stacked-parent checks are not used as acceptance evidence.
- PR #39 remains a test-only authorization-event prototype. Authentication, trusted scope display, durable event consumption/evidence, adapter-side authorization and production capability wiring remain blocked.
## Incremental checkpoint — 2026-12-14: PR #40 authorization-ingress design rebase

### Current verified parent stack

- PR #37 branch head `18279d9e48eb2f1507cb52819b2854aba09ace1f` is based on PR #36 `812ab0e...`; all required hosted checks are **PASS** (Guardian CI, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions).
- PR #38 branch head `13b5401ee36de303edcbc8ed0d41d1cdf0eefe42` is based on PR #37 `18279d9...`. Guardian CI, Rust 1.88 MSRV, and CodeQL Actions are **PASS**; CodeQL Rust was still **IN PROGRESS** at this checkpoint.
- PR #39 branch head `a69b91a422d8335106fcc10c8d09bd0a020f58d1` is based on PR #38 `13b5401...`. Its rebased source/test head `849674ae9816ba7d38fd3427207af2b42e605c82` passed exact local format, locked check, 214 locked tests, strict Clippy, and diff checks. Fresh exact-head hosted checks are pending.

### PR #40 design-only checkpoint rebased

- PR #40 `docs(agent): design authenticated durable authorization` was replayed from recorded old parent PR #39 head `0aeedcf8804c84c6262afe5f9e20d55f7324e4f2` onto new PR #39 head `a69b91a422d8335106fcc10c8d09bd0a020f58d1`. All five document-only commits replayed cleanly.
- New local PR #40 head: `fa78124a1bf16338b5e7a5c74dd05925ac18d522`; merge base exactly equals updated PR #39 `a69b91a...`.
- The unique patch remains a single document: `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md` (508 lines). No source, tests, dependencies, workflows, permissions, rulesets, branch protection, credentials, or runtime behavior changed.
- Design review verified coverage for a configured maintainer principal and registered credential; host-controlled bootstrap/enrollment/replacement/recovery; explicit exact-scope presentation and approval; origin/RP/challenge binding; host-generated authoritative request identity; atomic challenge/event consumption, grant issuance, and evidence append; database-enforced request uniqueness; SQLite WAL and durability boundary; crash/restart and ambiguous-response reconciliation; revocation and expiry; evidence integrity; consistent backup/restore and anti-rollback; external-side-effect exactly-once limits; adversarial verification; and separately gated implementation slices.
- The design explicitly excludes a second human reviewer, agent-mediated enrollment/approval/recovery, agent access to keys/database/approval channel, real adapters, production side effects, multi-host coordination, and SOC 2 certification claims. WebAuthn is a proposed initial adapter only; no dependency or implementation was added. SQLite is a design recommendation for a later separately approved single-host storage slice, not an active store.
- `git diff --check` and document-structure/content review **PASS**. A first automated exact-phrase marker check was discarded as too literal; actual document language and sections were inspected directly and cover the intended topics.
- PR #40 is still at its original remote head `f6382ca8007e71eaf7afcd45af42e87aa8c631ca` until this checkpoint is committed/pushed with a lease. Its base branch now resolves to PR #39 new head `a69b91a...`.

### Immediate next actions

1. Commit this checkpoint and push PR #40 using a lease against old remote head `f6382ca...`; verify remote SHA and PR base SHA.
2. Update the PR body with the exact new head/base and design-only findings; keep the PR draft and do not merge/mark ready as a proxy for implementation approval.
3. Continue PR #41 through #45 sequentially, replaying only each branch's commits after its recorded old parent SHA onto the newly rebased parent. Preserve all existing worktrees, docs, branch refs, and original historical checkpoint commits.
4. Poll the exact-hosted CodeQL Rust result for PR #38 and all fresh hosted checks for #39/#40. Queued, running, cancelled, neutral, skipped, or absent checks remain unverified.
5. No authenticator, SyntraKey, WebAuthn, SQLite, IPC, system identity, package, credential, or production coordinator code may be implemented until its own B0 decisions/evidence gates and explicit approval checkpoint are satisfied.

The manual checkpoint file remains an operator-maintained record, not a Guardian runtime checkpoint, durable audit log, or compliance evidence store.


## Incremental checkpoint — 2026-12-14: PR #40 authorization-ingress design rebased onto current PR #39

### Parent and rebase reconciliation

- PR #40 was rebased from its immediately previous parent PR #39 head `a69b91a422d8335106fcc10c8d09bd0a020f58d1` onto updated PR #39 head `96ab3304091d0efa58c128c4edb5e7c51d447fd5`.
- All six PR-specific documentation commits replayed. The only conflict was the append-only `docs/DEVELOPMENT_CHECKPOINTS.md` tail; it was resolved by preserving both the PR #39 settlement-hardening checkpoint and the prior PR #40 design checkpoint. No historical checkpoint was removed or rewritten.
- Updated the plan's parent metadata to PR #39 exact head `96ab330...`.
- Local PR #40 head after metadata correction: `abeafff095b78be6b33efc1bc955d4175a7ab0f4`; merge base exactly equals PR #39 `96ab330...`.
- PR #40 remains documentation-only. Its unique feature file is `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md` (508 lines, 18 level-two sections, 22 level-three sections); this checkpoint log is the second changed file.

### Design scope preserved

- The plan continues to specify a host-controlled approval surface, registered maintainer authenticator, challenge/origin/RP/scope binding, durable one-time authorization consumption, atomic grant/evidence transaction, SQLite single-host persistence recommendation, crash/restart reconciliation, revocation/expiry, backup/restore anti-rollback, and honest limits around external side-effect exactly-once semantics.
- It explicitly excludes agent-mediated enrollment/approval/recovery, agent access to keys/database/approval channel, second-human review, production adapters, multi-host coordination, merge/release/deployment authority, and SOC 2 certification claims.
- No source, tests, dependencies, lockfiles, credentials, workflows, permissions, package configuration, runtime behavior, or production integration changed.

### Validation and sequencing

- Plan structure review: **PASS** (508 lines; 18 level-two and 22 level-three sections retained).
- Parent metadata now points to PR #39 head `96ab330...`; historical references to older parent commits remain only in earlier checkpoint records.
- `git diff --check` **PASS**; no conflict markers remain.
- PR #39 exact-head hosted Guardian CI, Rust 1.88 MSRV, and CodeQL Rust/Actions checks must complete successfully before pushing/advancing PR #40. At this checkpoint, fresh checks for PR #39 head `96ab330...` are still running.
- PR #40 remote branch remains at previous head `727f6548409c03797dd762c27564d4978b642377`; after PR #39 gates pass, push with a force-with-lease against that exact SHA, verify remote read-back and base SHA, update PR metadata, and poll fresh exact-head checks.
- Keep PR #40 **DRAFT**. Continue PRs #41–#45 sequentially only after each parent is fixed and verified. No implementation, merge, release, or production authority is authorized by this design document.


## Incremental checkpoint — 2026-12-19: PR #40 design rebase onto fully verified PR #39

### Parent and rebase provenance

- PR #39 is fully verified and remains **OPEN / DRAFT** at head `b6c94ff726ebb3986bc495438cc6e68abe1347f4`, based on PR #38 `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`. Its exact-head hosted checks all pass: Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy.
- PR #40 original remote head was `2dbdd11868df3d13fa91a34c0d1f02515ea4f197`, with old base PR #39 head `78bda8c253bbadb3d5701d52df761550989fb035`. The remote ref was read back before rebase; original branch/worktrees were preserved.
- Replayed the eight PR-specific commits from exact old base `78bda8c...` onto verified PR #39 head `b6c94ff...`. The design document changes replayed without source conflicts. One conflict occurred only in the append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; both the current PR #39 checkpoint and the superseded historical December 14 PR #40 checkpoint were retained.
- New rebased PR #40 head before this documentation update: `90a7a8704f4600842b3046dac032fbddd8278050`; merge base exactly equals PR #39 `b6c94ff...`; eight PR-specific commits are present.
- The unique PR #40 patch is documentation-only: `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md` (508 lines) and this append-only checkpoint log. The document's parent metadata has been synchronized to PR #39 head `b6c94ff...`.

### Design review and retained boundary

- The plan specifies the host-side trust architecture for authenticated maintainer approval and durable one-time authorization: separate agent/approval channels, a dedicated host service identity, immutable canonical-scope binding, host-generated request/challenge/event IDs, authenticator and credential lifecycle, transactional challenge/event/grant/evidence issuance, request-level uniqueness, crash/restart and ambiguous-response reconciliation, revocation/expiry/time, evidence integrity, backup/restore/anti-rollback, and external-side-effect idempotency/reconciliation.
- It recommends a single-host SQLite backend only as a future design target, with local-filesystem/locking/flush constraints, WAL and full durability semantics, bounded busy handling, a consistent backup procedure, and explicit refusal to claim multi-host semantics. It does not add SQLite or any dependency.
- Acceptance criteria require adversarial authenticator, replay/concurrency, transaction/crash, storage-fault, revocation-race, evidence-tamper, isolation, and stale-backup tests. Implementation is split into separately approved slices A–E; no slice implicitly authorizes the next.
- The document explicitly excludes agent-mediated enrollment/approval/recovery, real filesystem/process/network/GitHub/model/deployment adapters, repository writes, commits, pushes, review publication, merges, releases, deployment, autonomous merge authority, multi-host coordination, and SOC 2 certification claims.
- No Rust source, tests, dependencies, workflows, GitHub App permissions, rulesets, branch protections, credentials, or runtime behavior changed. This PR is architecture/design only, not implementation approval.
- The older December 14 PR #40 checkpoint above is retained as historical evidence for its earlier parent/head and check state. This December 19 checkpoint supersedes its parent/base/head/status details.

### Document validation

- Relative-link validation for `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md` — **PASS** (no relative Markdown links in the design document).
- `cargo fmt --all -- --check` — **PASS** (no Rust files changed).
- `git diff --check` — **PASS**.
- Rust gates are inherited from exact verified parent PR #39 head `b6c94ff...`; no source/test changes are present in PR #40.

### Remote handoff

- This PR #40 rebased/doc-synchronized head is local only at this checkpoint. Before pushing, verify remote PR #40 still points to exact old head `2dbdd11868df3d13fa91a34c0d1f02515ea4f197`; update with `--force-with-lease` against that exact SHA and read back both remote head and PR base.
- PR #40 remains **OPEN / DRAFT**. Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and license-policy checks must pass on the final pushed head. Do not merge or mark ready.
- After PR #40's exact-head hosted checks pass, continue sequentially through PR #41–#45 using each recorded old parent SHA and separate worktrees. Preserve their design/assessment-only boundaries and all original branch/worktree/evidence state.


## PR #40 current-parent rebase and design verification — 2026-12-22

- PR #39's new exact pushed head is `68a42980a8609e6591656e2427b4afba0838913d`; PR #40 remains stacked on that branch until #39 is merged.
- PR #40's previous remote head was `9fa16dcc6bf3835c99eda695664d7b571477b515`; its prior base was PR #39's earlier head `b6c94ff726ebb3986bc495438cc6e68abe1347f4`.
- Rebased the PR #40 design-only commits onto the exact current PR #39 head `68a42980a8609e6591656e2427b4afba0838913d`. The append-only checkpoint conflict was resolved by preserving the new PR #39 current-parent record and the complete historical PR #40 design-review record. No source conflict or discarded history.
- The unique functional change remains one 508-line design document: `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md`; the other changed path is the append-only checkpoint log. No Rust source, tests, dependencies, workflows, permissions, credentials or runtime behavior changed.
- Design review covers authenticated host-owned WebAuthn approval, exact canonical scope presentation, host-generated request identity, challenge and event replay, atomic grant/evidence transaction, SQLite single-host design assumptions, crash/restart and ambiguous commit recovery, revocation/expiry, evidence integrity, consistent backup/restore, anti-rollback, external side-effect exactly-once limits, adversarial tests, and separately gated implementation slices. Agent enrollment/approval/recovery and agent access to credentials/database remain prohibited.
- `git diff --check` **PASS**; document outline/content review **PASS**; local Markdown-link check **PASS** (zero links present to resolve); conflict-marker scan **PASS**.
- This remains a proposal only. No WebAuthn dependency, SQLite implementation, authenticator, credential store, service identity, IPC endpoint, or production authorization path was added. SyntraKey B0 hardware/browser/OS acceptance remains separate and blocked pending the required evidence.
- This local checkpoint does not certify hosted checks. The new pushed PR #40 head and exact-head Guardian CI, CodeQL and third-party license-policy gates remain **PENDING / UNVERIFIED**.


## PR #40 parent synchronization after PR #39 update — 2026-12-22

- PR #39's latest pushed head is `8f3b79a56c90f186f26e2602e63ef3d0dfde8f7d`, with its own parent PR #38 at `7049aba0c441bf60af17d7c6b71356ffb5c0e684`.
- PR #40 was replayed onto the exact current PR #39 head. The unique functional patch remains one document, `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md` (508 lines); the parent synchronization changes only the checkpoint log. No Rust or build inputs, dependencies, workflows, permissions, credentials, or runtime paths were modified.
- Document outline/content review, security boundary review, local-link validation, conflict-marker scan, and `git diff --check` all pass. This proposal does not implement WebAuthn, SQLite, IPC, credential lifecycle, or production authorization; those remain separately gated work.
- The final pushed PR #40 head must receive fresh hosted Guardian CI, CodeQL Rust/Actions, and license-policy checks. Prior-head runs are not acceptance evidence for the newly rebased commit.


## PR #40 parent synchronization after PR #39 mainline rebase — 2026-12-22

- PR #39's final exact pushed head is `5d5537f59b68abd222c2ef4bbf4fbba7787a0ba4`, based on main at `c51a5e62e5c76942f89fe4178234f77167de4923`.
- PR #40 was replayed onto that exact parent. The sole functional change remains the 508-line `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md`; all other changes are append-only checkpoint history. No source, dependencies, credentials, permissions, workflows or runtime behavior changed.
- The design/security review and document-link check remain valid after this documentation-only parent alignment; `git diff --check` and conflict-marker scan pass. New exact-head hosted CI/MSRV/CodeQL/license results remain required.


## PR #40 rebase onto merged PR #39 — 2026-12-22

- PR #39 was merged into `main` at `81abcb8c250c5fc2fbe65f1678e94eb19e845135` after all exact-head hosted checks passed and zero unresolved review threads were present.
- PR #40's twelve unique design commits were replayed onto that exact merge commit. The new local source head before this parent note was `619173badcc9b9e41bfda869dff24ba285538ddb`; the unique functional diff remains the 508-line design plan, with append-only checkpoint history.
- Design header now identifies PR #39's actual merge commit, not its old stacked branch head. No code, dependencies, credentials, permissions, workflows or runtime behavior changed.
- Document-only validation: `git diff --check` **PASS**; relative Markdown link check **PASS** (no relative links to resolve); section/security-contract review **PASS**.
- PR #40 is to be retargeted to `main` at this merge commit. Its old stacked-parent CI is not treated as post-merge-parent acceptance; a new exact-head hosted checkset is required after synchronization.


## PR #40 main-target synchronization after PR #39 merge — 2026-12-22

- GitHub PR #40 is now retargeted from PR #39's merged branch to `main`; the exact base read-back is `81abcb8c250c5fc2fbe65f1678e94eb19e845135`.
- This documentation-only commit follows the base update so the hosted required workflows evaluate the current head against `main`, not the retired stacked parent.
- No implementation or runtime surface is added. Authenticated ingress, trusted presentation, durable transactional consumption, restart-safe replay, recovery, and production grant adapters remain design requirements only.
## Incremental checkpoint — 2026-12-14: PR #41 canonical validation hardening

### PR #41 rebase and source review

- PR #41 `feat(agent): add canonical authorization document v1` was rebased from its recorded original PR #40 base `f6382ca8007e71eaf7afcd45af42e87aa8c631ca` onto the updated PR #40 head `727f6548409c03797dd762c27564d4978b642377`. All 18 PR-specific commits replayed cleanly.
- Rebased implementation head before the corrective review commit: `4350b4abf73041a2a02d5f87c0a122cacb2ea84f`. The unique original patch was limited to `src/authorization_document.rs`, private registration in `src/lib.rs`, and `docs/PHASE_B_CANONICAL_AUTHORIZATION.md`.
- File-by-file review identified two contract mismatches before any remote push: the DNS allowlist validator accepted IPv4 literals despite the documented DNS-name-only policy; the canonical authorization path validator was looser than the already-approved Phase B portable-path grammar used by the coordinator.
- Corrective source/document commit: `5f4b9a648c68f770cf81dcab970b097abd6476ff` (`fix(agent): align canonical scope validation`). DNS validation now rejects IPv4 literals; IPv6 literals remain invalid under the DNS-label grammar. The path namespace now matches the coordinator: 256 paths, 128 KiB aggregate bytes, 512 bytes/path, 32 components, 128 bytes/component, ASCII-only, exact case-sensitive paths, no empty/dot/parent components, trailing dot/space, Windows-invalid characters/device-name stems, `.git` components, or case-insensitive prefix collisions. Interior spaces remain valid; trailing spaces do not.
- Added adversarial tests for IPv4 rejection, `.git` in mixed case, Windows reserved device names (including extensions), trailing dot/space, invalid characters, case-fold prefix collisions, path/component/count bounds, and permitted interior spaces. Updated the canonical schema document to describe the enforced path limits and exact DNS policy. No canonical encoding field, tag, digest algorithm, or fixed test vector changed.
- Exact local verification on source/test head `5f4b9a648c68f770cf81dcab970b097abd6476ff`: `cargo fmt --all -- --check` **PASS**; `cargo check --all-targets --locked` **PASS**; `cargo test --all-targets --locked` **PASS** (223 tests: 116 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary; zero failures); `cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` and `git diff --check origin/architecture/phase-b-auth-ingress-durable-consumption...HEAD` **PASS**.
- The module remains private and disconnected from authentication, approval, challenge, grant issuance, persistence, and execution paths. This slice provides deterministic validation/encoding/digest and pure state-transition vocabulary only. It does not implement WebAuthn, SQLite, IPC, an approval UI, production authorization, or real side effects.
- The local rebased branch is not yet pushed at this checkpoint. GitHub PR #41 remains on its original head `15ef2c52b62089918852436f47e9018f1093a9c1`; its base branch now resolves to updated PR #40 head `727f654...`. Push must use a force-with-lease against that exact old remote head and verify the read-back SHA before updating PR metadata.

### Hosted status and next actions

- At the previous status poll, PR #38 hosted checks were all **PASS**; PR #39 CodeQL Rust was **IN PROGRESS**; PR #40 CI/MSRV/CodeQL Rust were **IN PROGRESS**, while CodeQL Actions was **PASS**. Re-poll each exact SHA rather than carrying these states forward.
- After pushing PR #41, verify its base is the exact PR #40 head `727f654...`, verify only the expected three feature files plus `docs/DEVELOPMENT_CHECKPOINTS.md` are in its unique diff, and wait for fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions.
- Keep PR #41 draft pending exact hosted checks and review. Then rebase PR #42 from its recorded old parent PR #41 head `15ef2c52b62089918852436f47e9018f1093a9c1` onto the new PR #41 head. Continue PRs #43–#45 sequentially, preserving each original old-base SHA and using separate worktrees and force-with-lease pushes.
- All Slice B authentication, credential, WebAuthn, SQLite, IPC, SyntraKey, package, and production-integration work remains blocked until its specific B0 decisions/evidence gates and explicit approval. Passing the canonical-document tests does not authorize those implementations.


## Incremental checkpoint — 2026-12-14: PR #41 canonical authorization document rebased onto current PR #40

### Parent and rebase reconciliation

- PR #40's rebased local head is `bddf815b05a1b550f32ac85879dccd5559260b09`, based on PR #39 `96ab3304091d0efa58c128c4edb5e7c51d447fd5`.
- PR #41 was rebased from its immediately previous parent PR #40 head `727f6548409c03797dd762c27564d4978b642377` onto updated PR #40 head `bddf815...`. All 20 PR-specific commits replayed; the only conflict was the append-only checkpoint tail, resolved by preserving both PR #40 and PR #41 history. No source conflict occurred and no commit was skipped.
- Updated `docs/PHASE_B_CANONICAL_AUTHORIZATION.md` parent metadata to PR #40 exact head `bddf815...`.
- Local PR #41 head after parent metadata correction: `d97d063270aa1f7634ba865cdca7bcdae17dc0e4`; exact merge base equals PR #40 `bddf815...`.
- Exact Rust source/test head: `049aa8467d7732d09230a1d0453c8c2baa248407`. The two commits after it change documentation only.

### Scope and verification

- Unique PR #41 patch remains four files: `src/authorization_document.rs`, private registration in `src/lib.rs`, `docs/PHASE_B_CANONICAL_AUTHORIZATION.md`, and `docs/DEVELOPMENT_CHECKPOINTS.md`.
- File-by-file corrective review retained the strict DNS-name-only allowlist (IPv4/IPv6 literals rejected) and exact portable path grammar aligned with the capability coordinator: 256 paths, 128 KiB aggregate, 512 bytes/path, 32 components, 128 bytes/component, ASCII-only, exact spelling, no empty/dot/parent components, trailing dot/space, Windows-invalid characters/device names, `.git`, or case-fold prefix collisions. Interior spaces remain allowed.
- The module remains private and disconnected from authentication, approval, challenge, grant issuance, persistence, and execution paths. It provides deterministic validation/encoding/digest and pure state-transition vocabulary only.
- `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (225 tests: 118 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary; zero failures); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**.
- No WebAuthn, SQLite, IPC, approval UI, production authorization, real side effects, credentials, dependencies, workflows, or permissions were introduced.

### Remote handoff and sequencing

- PR #41 remote branch remains at previous head `773eb333cfa29ffbee00ba79621fc078dac02a93` until a force-with-lease push is performed and read back. Its base branch must resolve to PR #40 new head `bddf815...` before push.
- PR #39 exact-head Guardian CI and Rust 1.88 MSRV are **PASS**, CodeQL Actions is **PASS**, and CodeQL Rust is still **IN PROGRESS** at this checkpoint. PR #40 and PR #41 must remain local until their immediate parent gates complete in sequence.
- After PR #39 CodeQL Rust succeeds, push PR #40 with a lease against old remote head `727f654...`, verify its exact base/head, and wait for its fresh exact-head Guardian CI/MSRV/CodeQL Rust/Actions. Only then push PR #41 with a lease against old head `773eb333...` and verify its fresh checks.
- Keep PR #41 **DRAFT**. Continue PRs #42–#45 in order, preserving all worktrees, exact old-base SHAs, and append-only checkpoints. No merge, implementation approval, or production authority is granted by this validation document.


## Incremental checkpoint — 2026-12-19: PR #41 canonical authorization rebase onto verified PR #40

### Parent and rebase provenance

- PR #40 is fully verified and remains **OPEN / DRAFT** at head `9fa16dcc6bf3835c99eda695664d7b571477b515`, based on PR #39 `b6c94ff726ebb3986bc495438cc6e68abe1347f4`. Exact-head Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy all **PASS**.
- PR #41 original remote head was `0742f35df1709ad08a3be0874cf5bcc3ed40986f`, with old base PR #40 head `2dbdd11868df3d13fa91a34c0d1f02515ea4f197`. The remote ref was read before rebase; the original branch and prior worktrees were preserved.
- Replayed all 22 PR-specific commits from exact old base `2dbdd11...` onto verified PR #40 `9fa16dc...`. Source/test and feature documentation commits replayed without source conflicts. One conflict occurred only in append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; both current PR #40 and historical PR #41 checkpoint entries were retained.
- New rebased PR #41 head before the final documentation synchronization: `1c93f9503ee410327c19dcb317e066ff3938e77c`; merge base exactly equals PR #40 `9fa16dcc6bf3835c99eda695664d7b571477b515`; 22 PR-specific commits are present.
- Unique PR #41 patch is four files: `src/authorization_document.rs`, private module registration in `src/lib.rs`, `docs/PHASE_B_CANONICAL_AUTHORIZATION.md`, and this append-only checkpoint.

### File review and outstanding display-integrity requirement

- The canonical authorization data model remains private to the crate and is not wired into CLI, authentication, approval, challenge creation/consumption, grant issuance, persistence, or any operation adapter. It provides bounded validation, deterministic encoding, SHA-256 digest, and pure state-transition vocabulary only.
- The current source retains the prior corrective hardening for DNS-only allowlists (IPv4 literals rejected; IPv6 rejected by DNS grammar), exact portable path namespace, and PR #38 checked-subtraction/PR #39 one-time event-consumption changes in the inherited capability prototype.
- The fixed schema-v1 canonical test vector remains 763 bytes with SHA-256 `947bfb42f9c38d155287bd78866d0e65ac1bb12fd0940fe23f101406b19bba53`; no field tag, encoding, or digest algorithm changed.
- The scoped PR #41 review comment about Unicode bidi/invisible text remains **OPEN** as a future presentation-integrity gate. The schema preserves exact UTF-8 and rejects Unicode control characters, but `validate_text()` does not reject all format/default-ignorable characters. The canonical schema document now states that a future trusted approval UI must visibly escape or reject such input, preserve the underlying bytes/digest, and test at least U+202E, U+2066–U+2069, and U+200B (including directionality isolation between untrusted text and host-verified scope). This is not implemented or claimed as resolved here.
- Corrected a duplicated candidate-repository line in the canonical test-vector documentation and updated the schema document's parent metadata to the verified PR #40 head `9fa16dc...`.
- The earlier December 14 PR #41 checkpoint above is retained as historical evidence for its old parent/head and test results. This December 19 checkpoint supersedes those branch/base/head/status details.

### Exact local verification

- The original pre-rebase snapshot was separately checked while preparing the rebase; its run result is recorded only as preliminary evidence. The authoritative local gate results for the final documentation-synchronized rebased head are recorded below after the rebase and current-base changes.
- `cargo fmt --all -- --check` — pending final exact-head run.
- `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` — pending final exact-head run.
- `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` — pending final exact-head run.
- `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` — pending final exact-head run.
- `git diff --check` — pending final docs synchronization check.

### Remote handoff

- PR #41 remains local only at this checkpoint. Before pushing, verify remote PR #41 still points to exact old head `0742f35df1709ad08a3be0874cf5bcc3ed40986f`; then use `--force-with-lease` against that SHA and read back remote head and PR base.
- PR #41 must remain **OPEN / DRAFT**. Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license checks must pass on the final pushed head. Do not merge or mark ready.
- The canonical data-model tests do not authorize Slice B, WebAuthn, credential enrollment/recovery, SQLite, IPC, SyntraKey, production authorization, or real side effects. Continue PRs #42–#45 sequentially only after each exact parent has been pushed and all hosted gates have passed.


## Incremental checkpoint — 2026-12-19: PR #41 exact-head local verification

- Revalidated exact PR #41 source/document head `cd4a7a96ff6dc176f3225a7143961306941fbb1f` in the isolated worktree `pr41-canonical-auth-rebase-20261219`.
- `cargo fmt --all -- --check` — **PASS**.
- `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` — **PASS**.
- `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` — **PASS**, 230 tests across library (120), CLI (87), baseline fixture (1), evaluation corpus (1), review engine (15), and trust boundary (6); zero failures. The benchmark example compiled and reported zero tests.
- `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` — **PASS**.
- `git diff --check` — **PASS**; worktree clean before this append-only checkpoint update.
- No source, tests, dependencies, lockfiles, runtime behavior, approval UI, authenticator, credentials, or production integration changed in this verification checkpoint.
- The scoped display-integrity review item remains an unresolved future Slice B acceptance gate: exact UTF-8 task summaries may contain bidi/format/default-ignorable characters; the schema document requires a trusted renderer to visibly escape or reject them and test U+202E, U+2066–U+2069, and U+200B. This source-only data model does not claim to solve presentation safety.
- This entry records local verification only. The resulting documentation commit must receive fresh exact-head hosted CI, CodeQL, and license-policy checks. PR #41 remains **OPEN / DRAFT / UNMERGED**; B0 remains **PARTIAL / BLOCKED**.


## PR #41 display-integrity review linkage — 2026-12-22

- The scoped PR #41 review finding (Unicode bidi/format/default-ignorable task-summary characters) is explicitly preserved as **OPEN / B8 NOT CLOSED**. The canonical data model intentionally preserves exact UTF-8 bytes in the digest and is not a renderer.
- `docs/PHASE_B_CANONICAL_AUTHORIZATION.md` now explicitly maps this requirement to B8 in the technical acceptance register and to the descendant Slice B approval design `docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md` (PR #42). That design must enforce inert-text rendering, bidi isolation, visible escaping or rejection, and adversarial display tests for U+202E, U+2066–U+2069, and U+200B; the tests must prove untrusted task text cannot visually reorder trusted labels and escaping leaves canonical bytes/digest unchanged.
- This documentation linkage does not resolve B8. PR #41 remains a private, data-only canonical model; no approval UI, display adapter, WebAuthn ceremony, or production authorization is implemented. No approval surface may consume the type until the trusted renderer and tests are implemented and verified.


## PR #41 current-parent rebase and B8 review disposition — 2026-12-22

- PR #40's final pushed head is `47bcf362323951ec94508130db6ec0f1a88c402a`; PR #41 was replayed from its former parent `9fa16dcc6bf3835c99eda695664d7b571477b515` onto that exact head. Twenty-four PR-specific commits replayed; the only conflict was the append-only checkpoint log, resolved by retaining both current parent verification and historical PR #41 records.
- Exact implementation/rebase tree before the explicit B8 linkage append: `1f83c2fe09c81c97fb68b8d407b55297ce08f843`. Unique PR #41 diff at that point: `src/authorization_document.rs`, private module registration in `src/lib.rs`, `docs/PHASE_B_CANONICAL_AUTHORIZATION.md`, and `docs/DEVELOPMENT_CHECKPOINTS.md`.
- Prior code review of the canonical implementation corrected DNS IPv4 acceptance and aligned canonical path grammar with the coordinator. The module remains private and data-only: no approval, authentication, challenge, grant, persistence, or execution path consumes it.
- The scoped review on U+202E, U+2066–U+2069, and U+200B remains **OPEN as B8**. `validate_text()` intentionally preserves exact UTF-8 for digest identity and does not sanitize all bidi/format/default-ignorable characters. The canonical schema now explicitly maps the requirement to B8 and to descendant PR #42's Slice B presentation design. That design must require inert text, bidi isolation, visible escaping/rejection, and adversarial UI tests proving trusted labels cannot be visually reordered and canonical bytes/digest remain unchanged. PR #41 does not close B8; no approval UI may consume this type before the renderer and tests pass.
- Local current-parent verification on the updated tree: `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (223 tests, zero failures: 116 library, 84 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**. The explicit B8/vector presence check and conflict-marker scan also **PASS**.
- No Unicode dependency or canonical encoding change was added. The exact-byte digest behavior remains stable. The B8 linkage is a documentation/acceptance boundary, not a renderer implementation.
- The new PR #41 branch head, fresh hosted Guardian CI, MSRV, CodeQL Rust/Actions, and license-policy results remain **PENDING / UNVERIFIED** until push/read-back.
## Incremental checkpoint — 2026-12-14: PR #42 Slice B authenticator design rebase

### Parent stack status at this checkpoint

- PR #39 exact head `a69b91a422d8335106fcc10c8d09bd0a020f58d1`: all required hosted checks **PASS** (Guardian CI, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, Dependabot).
- PR #40 exact head `727f6548409c03797dd762c27564d4978b642377`: all required hosted checks **PASS** (Guardian CI, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, Dependabot).
- PR #41 exact head `773eb333cfa29ffbee00ba79621fc078dac02a93`: Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions were **IN PROGRESS** at the latest poll; Dependabot **PASS**. The exact local source/test head `5f4b9a648c68f770cf81dcab970b097abd6476ff` passed 223 tests and all locked Rust gates as recorded above. Re-poll hosted checks before marking #41 ready.

### PR #42 design-only checkpoint

- PR #42 `docs(agent): design Phase B Slice B approval ingress` was rebased from its recorded old parent PR #41 SHA `15ef2c52b62089918852436f47e9018f1093a9c1` onto updated PR #41 head `773eb333cfa29ffbee00ba79621fc078dac02a93`. Both PR-specific commits replayed cleanly.
- New PR #42 rebase head before header correction: `e6f6e6e6673082bbdef9de6b1130635c12cad058`; merge base exactly equals updated PR #41 head `773eb33...`.
- The unique design patch remains one file: `docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md` (311 lines). It specifies the host-controlled maintainer credential model, WebAuthn registration/assertion policy, origin/RP/session/challenge binding, explicit trusted UI approval, bidi/invisible-text handling, bootstrap/credential replacement/recovery, revocation ordering, process-local challenge consumption, failure/rate-limit behavior, acceptance tests, and downstream durable-storage boundary.
- The document explicitly excludes production grant issuance, SQLite, durable challenge/event consumption, production adapters, repository side effects, GitHub permission/ruleset changes, multi-host coordination, second reviewer, agent-mediated enrollment/approval/recovery, and SOC 2 certification claims. No source, tests, dependencies, credentials, workflows, permissions, or runtime behavior changed.
- Review found stale parent/base SHA metadata in the design header after rebase. The metadata-only correction now identifies PR #41 head `773eb333cfa29ffbee00ba79621fc078dac02a93` and PR #40 base design head `727f6548409c03797dd762c27564d4978b642377`.
- Design validation **PASS**: all 16 expected sections exist, required WebAuthn/hosted-approval/challenge/process-local/explicit-exclusion markers are present, no trailing whitespace, and `git diff --check` passes.
- The branch remains local at this checkpoint; remote PR #42 still points to original head `078fb3829d4815f1b82a9551ca5d1b75ef55ead9`. Push must use a lease against this exact old head, then verify the remote SHA and PR base SHA.

### Next actions

1. Append this checkpoint, commit, push PR #42 with a force-with-lease against old head `078fb382...`, verify remote head and PR base, and update the PR description.
2. Poll exact-head hosted checks for PRs #41 and #42. Queued, running, cancelled, neutral, skipped, or absent is not a pass.
3. Rebase PR #43 from its recorded old PR #42 parent `078fb3829d4815f1b82a9551ca5d1b75ef55ead9` onto the new PR #42 head. Then continue #44 and #45 sequentially using recorded base SHAs.
4. Keep every downstream branch draft; Slice B implementation is not authorized by this design proposal. Resolve every B0 decision and create/approve its separate implementation plan before any code/dependency/credential/UI/service/IPC changes.


## Incremental checkpoint — 2026-12-14: PR #42 authenticator design rebased onto current PR #41

### Parent and rebase reconciliation

- PR #42 was rebased from its immediately previous parent PR #41 head `773eb333cfa29ffbee00ba79621fc078dac02a93` onto updated PR #41 head `46dfaa99a3e40ab89640f643ba04a27f0d1443de`.
- All four PR-specific documentation commits replayed. The only conflict was the append-only `docs/DEVELOPMENT_CHECKPOINTS.md` tail; it was resolved by retaining both the PR #41 canonical-document checkpoint and the prior PR #42 design checkpoint. No historical checkpoint was deleted or rewritten.
- Updated the design's Parent metadata to PR #41 exact head `46dfaa...` and Base design metadata to PR #40 exact head `bddf815...`.
- Local PR #42 head after metadata correction: `2d04be2efae6c8b3f324233f0f96ee53cad36d27`; exact merge base equals PR #41 `46dfaa...`.

### Design scope and validation

- Unique PR #42 patch remains documentation-only: `docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md` (311 lines, 16 level-two sections) and this append-only checkpoint log.
- The design retains the host-controlled maintainer credential model, WebAuthn registration/assertion policy, origin/RP/session/challenge binding, explicit trusted UI approval, bidi/invisible-text handling, bootstrap/credential replacement/recovery, revocation ordering, process-local challenge consumption, failure/rate-limit behavior, acceptance tests, and downstream durable-storage boundary.
- It explicitly excludes production grant issuance, SQLite, durable challenge/event consumption, production adapters, repository side effects, GitHub permission/ruleset changes, multi-host coordination, second reviewer, agent-mediated enrollment/approval/recovery, and SOC 2 certification claims.
- No source, tests, dependencies, credentials, workflows, permissions, runtime behavior, or production integration changed.
- Structure validation: **PASS** (311 lines; 16 level-two sections); no trailing whitespace, no conflict markers, and `git diff --check` **PASS**.

### Remote handoff and sequencing

- PR #42 remote branch remains at previous head `155f01253fbbd7bfc2e25995a0ab5c5a6e7263d0` until a force-with-lease push is performed and read back. Its base must resolve to PR #41 new head `46dfaa...` before push.
- PR #40 exact-head hosted Guardian CI, Rust 1.88 MSRV, and CodeQL Rust/Actions checks must pass before PR #41 can be pushed; PR #41's fresh hosted checks must pass before PR #42 is pushed. No stale or parent-branch check substitutes for the exact child head.
- Keep PR #42 **DRAFT**. After its parent is fixed and verified, push with a lease against old head `155f012...`, verify remote/base, update PR metadata, and poll exact-head checks. Continue #43–#45 sequentially.
- This remains a design proposal only; no authenticator or production approval implementation is authorized.


## Incremental checkpoint — 2026-12-19: PR #42 Slice B design rebase onto verified PR #41

### Parent and rebase provenance

- PR #41 is fully verified and remains **OPEN / DRAFT** at head `cd4a7a96ff6dc176f3225a7143961306941fbb1f`, based on PR #40 `9fa16dcc6bf3835c99eda695664d7b571477b515`. Exact-head Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy all **PASS**.
- PR #42 original remote head was `b05cda0c6acc195e9093594dea359bbfa8a3add5`, with old base PR #41 head `0742f35df1709ad08a3be0874cf5bcc3ed40986f`. The remote ref was read before rebase; original branch/worktrees remain preserved.
- Replayed all six PR-specific commits from exact old base `0742f35...` onto verified PR #41 head `cd4a7a9...`. The design document commits replayed cleanly. One conflict occurred only in append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; both current PR #41 and historical PR #42 checkpoint entries were retained.
- New rebased PR #42 head before final documentation synchronization: `40980accfd32562b343e49be49defc7b3b5d56db`; merge base exactly equals PR #41 `cd4a7a96ff6dc176f3225a7143961306941fbb1f`; six PR-specific commits are present.
- Unique PR #42 patch is documentation-only: `docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md` (311 lines) and append-only `docs/DEVELOPMENT_CHECKPOINTS.md`.

### Design review and retained boundaries

- The design keeps the single-accountable-maintainer model, host-installed trusted approval UI, WebAuthn registration/assertion with required user verification, exact challenge/origin/RP/document-digest binding, explicit human confirmation, host-generated challenge/session/request/event IDs, credential lifecycle, local-console bootstrap and recovery, revocation serialization, bounded failure/rate-limit handling, and an isolated fake-store contract.
- It distinguishes WebAuthn credential proof, host-side canonical-document binding, and human approval; WebAuthn does not cryptographically sign the entire authorization document or prove what a person saw. A digest alone is not display-integrity proof.
- The design explicitly states that Slice B challenge consumption is process-local only. SQLite/durable challenge and authorization-event consumption, crash/restart replay resistance, atomic grant/evidence issuance, production adapters, and real side effects remain later Slice C/D or separate gates.
- The design's Unicode display requirements now explicitly include adversarial presentation vectors U+202E, U+2066–U+2069, and U+200B; tests must verify that untrusted strings cannot visually reorder host-verified labels and that the canonical document bytes/digest remain unchanged. This carries forward the still-open PR #41 presentation-integrity review finding without claiming that a renderer exists.
- The header metadata now points to verified PR #41 head `cd4a7a9...` and PR #40 base design head `9fa16dc...`.
- No Rust source, tests, dependencies, credentials, authenticator, SQLite, IPC, workflow, GitHub permission/ruleset, package, runtime behavior, or production integration changed. This PR remains design-only and does not authorize Slice B implementation.
- The older December 14 PR #42 checkpoint above remains as historical evidence; this December 19 checkpoint supersedes its parent/base/head/check-status details.

### Document validation

- Structure review — **PASS** (311-line design document; 16 level-two sections).
- Relative Markdown links — **PASS** (no relative links in the design document).
- `cargo fmt --all -- --check` — **PASS** (no Rust files changed).
- `git diff --check` — **PASS**.
- Rust gates are inherited from verified parent PR #41 head `cd4a7a9...`; PR #42 contains no source/test changes.

### Remote handoff

- PR #42 remains local only at this checkpoint. Before pushing, verify its remote branch still points to exact old head `b05cda0c6acc195e9093594dea359bbfa8a3add5`; update with `--force-with-lease` against that exact SHA and read back remote head and PR base.
- Keep PR #42 **OPEN / DRAFT**. Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license-policy checks must pass before advancing to PR #43.
- PR #43 has been prepared in a separate worktree from its exact old head `4e653522...`, based on old PR #42 head `b05cda0...`; do not rebase it until this PR #42 head is pushed and all required checks pass.


## Incremental checkpoint — 2026-12-20: PR #42 advanced onto verified PR #41 final head

### Parent-stack correction

- PR #41 final checkpoint commit `fbc9441bb1bad2f7bd69bdff3b94c2b8853de6d1` completed exact-head local verification and all fresh hosted checks (Guardian CI #516, CodeQL #238, License Policy #89: **PASS**).
- PR #42 had remained based on the preceding PR #41 source/test head `cd4a7a96ff6dc176f3225a7143961306941fbb1f`; its remote head before this rebase was verified as `343d1472ec33a8c2a08c774a6ea447dea325c026`.
- Replayed all seven PR #42-specific commits from the exact old base `cd4a7a9...` onto PR #41 final head `fbc9441...`. The only conflict was the append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; both the PR #41 final verification checkpoint and the historical PR #42 checkpoint were retained. No feature-source conflict occurred.
- New PR #42 head after rebase, before final metadata/checkpoint synchronization: `cfdd800ccef63e2f559401c8f3b5d7f44e64a4d7`; merge base exactly equals PR #41 `fbc9441...`.
- Updated the Slice B design header's parent metadata to PR #41 final head `fbc9441...`. Feature scope remains documentation-only: `docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md` plus this append-only checkpoint. No Rust source, tests, dependencies, credentials, UI, authenticator, workflow, permissions, or runtime behavior changed.

### Validation and handoff

- Relative Markdown link validation and document-structure review — pending final confirmation in this checkpoint.
- `git diff --check` — pending final confirmation.
- Push must use a lease against exact previous remote PR #42 head `343d1472ec33a8c2a08c774a6ea447dea325c026`; then read back remote SHA and PR base SHA. PR #42 remains **OPEN / DRAFT / UNMERGED**.
- Fresh hosted CI, CodeQL, and license-policy checks are required for the final pushed head. Only after they pass may PR #43 be rebased onto the new PR #42 head. Keep all downstream branches draft and do not begin Slice B implementation.


## Incremental checkpoint — 2026-12-20: PR #42 principal and localhost origin precision

- A targeted consistency pass found that the original Slice B design allowed "one or more" principals, while the later PR #43 amendment and PR #44 implementation plan constrain the first release to exactly one maintainer principal with multiple credentials allowed. Updated the foundational design to the same single-principal boundary; multi-principal/quorum/delegation expansion requires a new threat-model and policy review.
- Clarified that WebAuthn RP IDs do not contain scheme or port. For `http://localhost:<port>`, the RP ID is `localhost`, so RP-ID scoping is not port isolation. The relying party must validate the exact configured `clientDataJSON.origin`, including scheme/host/port, during registration and assertion; Host/Origin request checks remain complementary. This aligns the foundational design with PR #43's port-near-miss test and PR #44's exact-origin acceptance requirements.
- No source, tests, dependencies, credentials, UI, authenticator, or runtime behavior changed. The update is documentation-only; hosted checks must run on the new exact head.


## Incremental checkpoint — 2026-12-20: PR #42 remove localhost cookie-session assumption

- Review of the proposed `localhost` approval transport found that the prior design required security-sensitive session cookies. RFC 6265 §8.5 states that cookies do not provide isolation by port; the current HTTP cookie revision preserves this warning. Cookie attributes such as Secure, HttpOnly, SameSite, host-only scope, and prefixes do not provide a localhost-port boundary.
- Corrected the design to prohibit Cookie-based approval-session authentication on the shared `localhost` host. A non-ambient, short-lived, origin-scoped session proof is now the candidate; the document describes an in-memory bearer token sent explicitly in an Authorization header, with no CORS, strict Origin/Host checks, no URL/referrer/persistent-storage/log exposure, and separate WebAuthn + explicit-gesture authority. Final token semantics remain an implementation-planning/security-review gate, not a selected runtime design.
- Added adversarial acceptance cases requiring a service on another localhost port to receive neither a cookie nor the session proof, cross-origin forms/navigation to fail without the explicit header, and proof expiry/revocation/secret hygiene to be tested.
- No source, tests, dependencies, credentials, UI, service, or runtime behavior changed. New exact-head hosted checks are required.


## PR #42 current-parent rebase and B8 presentation handoff — 2026-12-22

- PR #41's final pushed head is `a6b6ed4de87934194dd962e809a33fc333175c74`; PR #42's original parent was `fbc9441bb1bad2f7bd69bdff3b94c2b8853de6d1`.
- Rebased the ten PR-specific commits onto exact current PR #41 head `a6b6ed4de87934194dd962e809a33fc333175c74`. The only conflict was the append-only checkpoint log, resolved by retaining both current PR #41 B8 disposition/verification and the full historical PR #42 design checkpoint.
- Current unique PR #42 change remains one design document `docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md` plus append-only checkpoint history. Header metadata now identifies exact parent PR #41 head `a6b6ed4...` and base design PR #40 head `47bcf362323951ec94508130db6ec0f1a88c402a`.
- The design specifies a host-owned approval boundary, exact origin/RP binding, WebAuthn registration/assertion policy, host-owned principal and credential lifecycle, explicit maintainer gesture, challenge/session/document-digest binding, bootstrap/recovery/revocation, process-local assurance limits, adversarial tests, and explicit separation from durable grant issuance and production adapters.
- The B8 handoff from Slice A is now explicit. Untrusted strings must remain inert, be bidi-isolated, and have bidi/zero-width/invisible formatting visibly escaped or rejected. Required adversarial vectors are U+202E, U+2066–U+2069, and U+200B, proving trusted scope labels cannot be reordered and exact canonical bytes/digest remain unchanged. The design states these tests are **required future implementation tests**, not tests already run, and B8 remains open until the renderer and tests pass.
- This remains a design-only proposal. No WebAuthn package, authenticator, SQLite, credential, IPC endpoint, privileged service, UI, code, tests, permission, or production authorization path was added.
- Document structure, exact design header metadata, B8 wording, and the explicit non-implementation boundary were reviewed; `git diff --check` **PASS**; conflict-marker scan **PASS**. The PR's new pushed head and fresh hosted Guardian CI, MSRV, CodeQL Rust/Actions, and license-policy results remain **PENDING / UNVERIFIED**.



## PR #41 rebase onto synchronized PR #40 head — 2026-12-22

- PR #40's final synchronized head is `fc7b0568a0441a5e9fcc144f8a5f842ef00160eb`, based on main after PR #39 merge `81abcb8c250c5fc2fbe65f1678e94eb19e845135`.
- PR #41's canonical-document implementation was replayed onto that exact PR #40 head. Twenty-five PR-specific commits replayed; an append-only checkpoint conflict was resolved by preserving both complete PR #40 current-main/synchronization entries and historical PR #41 implementation/review entries. No Rust-source conflict occurred.
- Exact pre-log source/test head: `ac37e474685f02e785b1ddbc767fc11e79bad94b`. Unique functional changes remain private `src/authorization_document.rs`, private registration in `src/lib.rs`, and the canonical schema document; checkpoint history is append-only.
- Local current-parent verification on this exact source/test tree: `cargo fmt --all -- --check` **PASS**; `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked` **PASS**; `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked` **PASS** (230 tests, zero failures: 120 library, 87 CLI, 1 baseline fixture, 1 evaluation corpus, 15 review-engine, 6 trust-boundary); `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings` **PASS**; `git diff --check` **PASS**; no conflict markers **PASS**.
- B8 remains OPEN: canonical `task_summary` preserves exact UTF-8 digest-bound bytes and `validate_text()` is not a visual sanitizer. The schema explicitly requires the future trusted Slice B renderer to use inert text, bidi isolation, visible escaping/rejection, and adversarial U+202E/U+2066–U+2069/U+200B tests proving trusted scope labels cannot be visually reordered and the canonical digest is unchanged. No approval UI consumes this type; this PR does not close B8.
- The module remains private/data-only and disconnected from authentication, approval, challenge, grant issuance, persistence, and execution. No production authorization, WebAuthn, SQLite, IPC, credentials, or side effects are enabled.
- The new remote head, fresh current-parent hosted Guardian CI/MSRV/CodeQL/license results, and retarget to main after PR #40 merge remain **PENDING / UNVERIFIED**.


## PR #41 main-target synchronization after PR #40 merge — 2026-12-22

- GitHub PR #41 is now retargeted from PR #40's merged branch to `main`; API read-back confirms the exact base SHA `7d52b5d6119e9beeeeed3bf32d665c5f89a4919b`.
- The following synchronization commit is documentation-only and requests fresh exact-head hosted validation against `main`. Prior checks on the older stacked parent are not substituted for new checks.
- Source/build inputs remain byte-identical to the locally validated PR #41 tree `ac37e474685f02e785b1ddbc767fc11e79bad94b`: `src/authorization_document.rs`, `src/lib.rs`, `Cargo.toml`, and `Cargo.lock` have identical blob IDs. The 230-test, fmt, locked-check, strict-Clippy and diff-check results remain applicable; the parent rebase itself introduced no source delta.
- B8 remains OPEN and blocks future approval UI use until the host-owned renderer and bidi/zero-width/invisible-format adversarial tests pass. The private canonical data model remains disconnected from authentication, authorization, persistence, grant, and execution paths.


## PR #41 B8 model-boundary filter — 2026-12-23

**Status: LOCAL VERIFIED on the isolated PR #41 follow-up branch; NOT MERGED; hosted checks and independent reviewer disposition remain pending. B8 is PARTIAL / OPEN, not closed.**

- Added a version-pinned Unicode 17.0.0 Default_Ignorable_Code_Point range table from the official Unicode DerivedCoreProperties.txt data. The task-summary validator rejects every code point in that property and also explicitly rejects U+FFF9–U+FFFB interlinear annotation controls and U+13430–U+13440 Egyptian hieroglyph format controls, in addition to the pre-existing Unicode control-character rejection.
- The explicit reviewer examples U+202E, U+2066–U+2069, and U+200B are rejected before canonical encoding/digesting. The range regression test checks start, midpoint, and end of each pinned range. A second test confirms ordinary multilingual/combining text remains accepted, exact accepted UTF-8 bytes are retained without normalization, repeat digests are stable, and visually equivalent precomposed/decomposed byte sequences have distinct digests.
- The pinned table covers 4,174 Unicode 17.0.0 Default_Ignorable_Code_Point values. The additional U+FFF9–U+FFFB and U+13430–U+13440 ranges are explicit format-control policy additions, not represented as members of that derived property.
- Compatibility impact is intentional and must remain documented: task summaries containing ZWNJ/ZWJ or variation selectors are rejected, which may constrain some script-shaping and emoji sequences. Do not relax without pinned Unicode-data review, adversarial tests, and independent security review.
- Local Rust 1.89 verification: formatting check **PASS**; locked all-target check **PASS**; full all-target tests **PASS** (232 tests, zero failures: 122 library, 87 CLI, one baseline fixture, one evaluation corpus, 15 review-engine, six trust-boundary); strict all-target/all-features Clippy with -D warnings **PASS**; git diff --check **PASS**. Both focused B8 tests passed. The existing canonical deterministic byte/digest vector test passed unchanged.
- Canonical encoding fields, digest algorithm, dependencies, Cargo manifests/lockfiles, database state, credentials, permissions, production authorization, and side-effect paths were not changed.
- **Remaining B8 gate:** no trusted approval UI/renderer exists. Any future approval UI must display summaries as inert text, isolate directionality, separate untrusted summary from host-verified identity/policy fields, and pass adversarial visual-order tests. Model validation is a partial defense, not proof of visual safety. B8 remains PARTIAL / OPEN pending a trusted renderer, presentation tests, independent review, and exact-head hosted verification.

## PR #42 current-parent and absolute-expiry contract — 2026-12-23

- Synced the Slice B design branch with PR #41's B8-hardened canonical authorization head `e48154407e5ad8321ae326c197203714f3a5ad6c` using a merge commit; original history was retained and no force-push is required.
- Resolved overlapping canonical-model files in favor of the exact PR #41 B8-hardened versions. The Unicode 17.0.0 default-ignorable/format-control rejection and regression tests are retained. Overlapping checkpoint history was combined append-only; the PR #42 design history and PR #41 B8 checkpoints are both preserved.
- Tightened the Slice B assertion contract: document absolute UTC expiry is rechecked at the final authorization serialization point, independently of the monotonic two-minute challenge deadline; uncertain/unavailable trusted UTC fails closed. The trusted-time source and rollback/uncertainty policy remain B0 decisions, not implemented behavior.
- This remains documentation/design synchronization. No WebAuthn dependency, credential, authenticator, UI, IPC, service, production authorization, grant, or side-effect path was added. Local source/test validation and fresh exact-head hosted checks are required before the PR can advance.


## Incremental checkpoint — 2026-12-23: PR #42 exact-head Codex design remediation

- Starting PR #42 head: 0044c57127d63d51613a3c223b727b2763621762; synchronized parent PR #41 head: e48154407e5ad8321ae326c197203714f3a5ad6c.
- The completed exact-head Codex review identified a stale parent header, an unspecified B7 maximum authorization-document lifetime, and a missing recheck at the later durable grant-issuance boundary. The older strict CollectedClientData review requirement is also made explicit in the foundational Slice B design so it is not left only to a downstream amendment.
- Updated the design header to the exact synchronized PR #41 parent. Defined a 60-minute maximum remaining authorization lifetime (MAX_AUTHORIZATION_DOCUMENT_TTL_MS = 3,600,000) at first trusted-host admission, with checked arithmetic, explicit exact-boundary acceptance cases, no document rewriting, and a B0 review requirement for any increase.
- Specified bounded clientDataJSON parsing for registration and assertion: duplicate-key rejection, valid unknown-member/order tolerance, exact raw-byte preservation for the signed-input hash, exact origin comparison, and fail-closed crossOrigin/topOrigin rules.
- Added the Slice D requirement to recheck document expiry inside the durable grant transaction after acquiring its serialization boundary; a document expiring after assertion verification must yield no grant, evidence, or handle. Trusted-time uncertainty continues to fail closed.
- Documentation-only change: no Rust source, tests, dependencies, credentials, authenticator, renderer, database, IPC, service, permission, or production side-effect path was added. B8 remains PARTIAL / OPEN; trusted time and the durable issuance service remain unimplemented B0/Slice C/D gates.
- This checkpoint is included in the review-remediation commit; exact resulting branch head and hosted verification are recorded by the push read-back and subsequent PR status update. No merge is authorized by this checkpoint.

## Incremental checkpoint — 2026-12-14: PR #43 Slice B security amendments rebase

### Hosted stack status

- PR #39 head `a69b91a422d8335106fcc10c8d09bd0a020f58d1`: all required hosted checks **PASS**.
- PR #40 head `727f6548409c03797dd762c27564d4978b642377`: all required hosted checks **PASS**.
- PR #41 head `773eb333cfa29ffbee00ba79621fc078dac02a93`: Guardian CI, Rust 1.88 MSRV, CodeQL Actions, and Dependabot **PASS**; CodeQL Rust remains **IN PROGRESS** at the latest poll. Its local exact source/test head `5f4b9a6...` passed 223 tests and all local locked gates.
- PR #42 head `155f01253fbbd7bfc2e25995a0ab5c5a6e7263d0`: Dependabot **PASS**; Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions **IN PROGRESS** at the latest poll.

### PR #43 design amendment rebase

- PR #43 `docs(agent): amend Slice B security design and planning gate` was rebased from its recorded old parent PR #42 head `078fb3829d4815f1b82a9551ca5d1b75ef55ead9` onto updated PR #42 head `155f01253fbbd7bfc2e25995a0ab5c5a6e7263d0`. Its single documentation commit replayed cleanly.
- New PR #43 head before parent metadata correction: `0891cea6abed19f5383db1b575aad04217b3564b`; merge base exactly equals updated PR #42 head `155f012...`.
- Unique patch remains one file, `docs/PHASE_B_SLICE_B_DESIGN_REVIEW_AMENDMENTS.md` (188 lines). It amends the Slice B design with explicit origin/embedding policy, JSON-compatible duplicate-detecting parsing, preservation of exact clientDataJSON bytes, distinctions between WebAuthn credential proof, host-side canonical-digest binding and human approval, single configured maintainer principal cardinality, eight implementation-planning decisions, additional lifecycle requirements, an adversarial acceptance matrix, and implementation-plan deliverables.
- The source's normative link is the W3C WebAuthn Level 3 Recommendation. Current W3C materials identify Level 3 as the Recommendation published 2026-08-25; the current spec describes CollectedClientData as extensible and requires tolerance of unknown keys and key reordering. This supports the amendments' parser requirements. The link remains the stable W3C Level 3 TR URI.
- The document explicitly does not authorize Slice B implementation, authenticator integration, durable storage, capability issuance, production authorization, repository side effects, GitHub changes, or SOC 2 claims. No code/dependency/workflow/credential/runtime changes.
- Corrected the stale Parent metadata to PR #42 exact head `155f01253fbbd7bfc2e25995a0ab5c5a6e7263d0`.
- Document validation **PASS**: all 10 sections present, required WebAuthn/client-data/origin/parser/assurance/principal/planning/acceptance markers present, no trailing whitespace, and `git diff --check` passes.
- Current local branch is not yet pushed at this checkpoint. Remote PR #43 remains at original head `7eb4b4e60226ce5cdae0dc8897c5100a56fd5ee7`. Push must use a force-with-lease against that exact old head and verify the remote SHA and PR base.

### Next actions

1. Commit this checkpoint, push PR #43 with a force-with-lease against `7eb4b4e...`, verify exact remote SHA/base, and update the PR description.
2. Poll PR #41 CodeQL Rust and PR #42 all required exact-head checks; any queued/running/cancelled/neutral/skipped check is not a pass.
3. Rebase PR #44 from its recorded old PR #43 parent `7eb4b4e60226ce5cdae0dc8897c5100a56fd5ee7` onto the new PR #43 head. Then rebase PR #45 from its recorded old PR #44 parent `d3448357d941c7e9e04d99e9bb7f44174bfa1cb6` onto the new #44 head.
4. Keep PRs #41–#45 drafts until parent ordering, exact-head CI, security review, and the explicitly separate Slice B implementation approval are complete.


## Incremental checkpoint — 2026-12-14: PR #43 design-review amendments rebased onto current PR #42

### Parent and rebase reconciliation

- PR #43 was rebased from its immediately previous parent PR #42 head `155f01253fbbd7bfc2e25995a0ab5c5a6e7263d0` onto updated PR #42 head `be0ec7be7f77a96cbd7734b5a80b7084a85f6213`.
- All three PR-specific documentation commits replayed. The only conflict was the append-only checkpoint tail; it was resolved by retaining both PR #42 and PR #43 checkpoint entries. No historical checkpoint was deleted or rewritten.
- Updated the design-review document's Parent metadata to PR #42 exact head `be0ec7...`.
- Local PR #43 head after metadata correction: `7df29beb97847504a36ce6efcda5c36de3ab576d`; exact merge base equals PR #42 `be0ec7...`.

### Design scope and validation

- Unique PR #43 patch remains documentation-only: `docs/PHASE_B_SLICE_B_DESIGN_REVIEW_AMENDMENTS.md` (188 lines, 10 level-two sections) and this append-only checkpoint log.
- The amendments preserve the separate approval design and clarify WebAuthn client-data validation, approval assurance, initial principal model, implementation decisions, and adversarial acceptance tests. They remain a design-review/implementation-planning gate, not an implementation authorization.
- No source, tests, dependencies, credentials, workflows, permissions, runtime behavior, authenticator integration, durable storage, production authorization, or repository side effects changed.
- Structure validation: **PASS** (188 lines; 10 level-two sections); relative Markdown link validation: **PASS**; no trailing whitespace, no conflict markers, and `git diff --check` **PASS**.

### Remote handoff and sequencing

- PR #43 remote branch remains at previous head `2216f395160fff9c39de36fdd7cd1f68db4df1e3` until a force-with-lease push is performed and read back. Its base must resolve to PR #42 new head `be0ec7...` before push.
- PR #42 must be pushed and pass fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions before PR #43 is pushed. Parent and previous-head checks do not substitute.
- Keep PR #43 **DRAFT**. After PR #42 gates pass, push with a lease against old head `2216f39...`, verify remote/base, update PR metadata, and poll exact-head checks. Continue #44–#45 sequentially.
- No implementation, authenticator integration, production authorization, merge, release, or SOC 2 certification is authorized by this design-review document.


## Incremental checkpoint — 2026-12-19: PR #43 Slice B design amendments rebased onto verified PR #42

### Parent and rebase provenance

- PR #42 is fully verified and remains **OPEN / DRAFT** at head `343d1472ec33a8c2a08c774a6ea447dea325c026`, based on PR #41 `cd4a7a96ff6dc176f3225a7143961306941fbb1f`. Exact-head Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy all **PASS**.
- PR #43 original remote head was `4e653522da4ec33317f1ef706c8e87c6a4fd26cc`, with old base PR #42 head `b05cda0c6acc195e9093594dea359bbfa8a3add5`. The remote ref was read before rebase; the original branch and worktrees were preserved.
- Replayed all five PR-specific commits from exact old base `b05cda0...` onto verified PR #42 head `343d147...`. The security-amendment document replayed cleanly. One conflict occurred only in append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; both the current PR #42 and historical PR #43 checkpoint entries were retained.
- New rebased PR #43 head before final docs synchronization: `9c895e88343f8f0744846dc51b8de0d63784fd00`; merge base exactly equals PR #42 `343d1472ec33a8c2a08c774a6ea447dea325c026`; five PR-specific commits are present.
- Unique PR #43 patch is documentation-only: `docs/PHASE_B_SLICE_B_DESIGN_REVIEW_AMENDMENTS.md` (188 lines) and append-only checkpoint log. Updated its Parent metadata to exact verified PR #42 head `343d147...`.

### Design review and retained boundaries

- The amendments specify identical WebAuthn client-data validation for registration and assertion: extensible JSON with arbitrary member order and unknown members tolerated, duplicate member names rejected, exact configured origin, absent/false-only `crossOrigin`, rejection of any `topOrigin` in the non-embedded initial client, and exact original `clientDataJSON` bytes preserved for signature verification.
- The security assurance statement distinguishes credential proof, host-side canonical-document digest binding, and actual human approval/display. WebAuthn does not sign the full authorization document or prove what the maintainer saw or understood.
- The first deployment is one configured accountable maintainer principal with multiple possible credentials; multi-principal, quorum, delegation, and second-person approval require a separate threat-model change.
- The amendments carry forward the PR #41 presentation-integrity issue: the trusted approval UI must inertly render untrusted Unicode, visibly escape or reject bidi/zero-width/invisible formatting, and test U+202E, U+2066–U+2069, and U+200B so task text cannot visually reorder verified scope. This does not resolve or close the PR #41 review comment; no UI exists in these design documents.
- Eight implementation-planning decisions and unresolved platform/browser, origin/RP/port, library/version/parser, algorithm, bootstrap IPC, UI packaging, and store-contract values remain explicit. They must be evidenced in a separate implementation plan before Slice B source changes.
- No source/tests, dependency, credential/authenticator integration, durable storage, SQLite, IPC, workflows, GitHub permissions/rulesets, runtime behavior, capability grant, production authorization, repository side effect, merge/release authority, or SOC 2 claim was added. PR #43 remains a design-only review gate.
- The older December 14 PR #43 checkpoints remain as historical evidence; this December 19 checkpoint supersedes their old parent/head/check status.

### Document validation

- Structure validation — **PASS** (188 lines; 10 level-two sections).
- Relative Markdown link validation — **PASS** (2 relative links; both resolve).
- `git diff --check` — **PASS**.
- `cargo fmt --all -- --check` — **PASS** (no Rust files changed).
- Rust gates are inherited from verified parent PR #42 head `343d147...`; PR #43 contains no source/test changes.

### Remote handoff

- PR #43 remains local only at this checkpoint. Before pushing, verify remote branch still points to exact old head `4e653522da4ec33317f1ef706c8e87c6a4fd26cc`; update using `--force-with-lease` against that exact SHA and read back both remote head and PR base.
- Keep PR #43 **OPEN / DRAFT**. Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license-policy checks must all pass before advancing to PR #44.
- PR #44 is prepared in a separate worktree from exact old head `7193531d9e457f547e4dfd33b656cdfd2fe0e353`, based on old PR #43 head `4e653522...`; do not rebase it until PR #43's new head is pushed and all required checks pass.


## Incremental checkpoint — 2026-12-20: PR #43 localhost session-isolation acceptance

### Parent and rebase provenance

- PR #42 final head `39e60b101085f859a1e1e55a83a82e8261123d3b` passed all exact-head hosted workflows: Guardian CI #519, CodeQL #241, and third-party License Policy #92.
- PR #43 local branch head before rebase was `060bd3502bb4a51c6c01b6376ee34d3a8fc9572d`; its merge base was exact old parent PR #42 head `343d1472ec33a8c2a08c774a6ea447dea325c026`. The remote PR #43 branch was read back at the same old head before mutation.
- Replayed all six PR #43-specific commits onto verified PR #42 final head `39e60b101085f859a1e1e55a83a82e8261123d3b`. Only append-only `docs/DEVELOPMENT_CHECKPOINTS.md` conflicted; preserved the PR #42 parent advancement and cookie-session correction entries together with PR #43's historical checkpoint. No feature-document conflict occurred.
- Rebased PR #43 feature document remains `docs/PHASE_B_SLICE_B_DESIGN_REVIEW_AMENDMENTS.md`; updated its Parent metadata to exact PR #42 final head `39e60b1...`.

### Session-isolation correction carried into acceptance contract

- Added the localhost cookie-port-isolation requirement: cookies are not isolated by port and must not authenticate the approval session. Cookie attributes do not create a localhost-port trust boundary.
- Clarified that RP ID `localhost` contains no port, so the relying party must keep exact scheme/host/port checking on the WebAuthn client-data `origin` during both registration and assertion; Host and request-Origin checks are additional layers.
- Added a provisional non-ambient session-proof candidate: short-lived token held only in trusted page memory and explicitly sent in Authorization header; no URL/referrer/persistent-storage/log exposure; CORS disabled; exact Origin/Host and separate explicit gesture + WebAuthn assertion remain required. This is not an implementation decision or approval.
- Added tests for cookie rejection regardless of attributes, cross-origin form/navigation without Authorization header, no CORS leakage, proof expiry/rotation/revocation/session binding, and stale/missing/wrong-document proof. If a defensible mechanism is not proven, approval HTTP stays disabled/non-authorizing.
- No source, tests, dependencies, credential data, UI, service, or runtime behavior changed. Fresh exact-head CI/CodeQL/license checks are required.


## PR #43 current-parent rebase and review amendments — 2026-12-22

- PR #42's final pushed head is `a2f159c4b0806135f9d8041ebed79885e24e34ce`; PR #43's original parent was `39e60b101085f859a1e1e55a83a82e8261123d3b`.
- Rebased PR #43's seven unique commits onto exact current PR #42 head `a2f159c4b0806135f9d8041ebed79885e24e34ce`. The only conflict was the append-only checkpoint log; both current B8/PR #42 history and all incoming PR #43 history were retained.
- Unique functional change remains `docs/PHASE_B_SLICE_B_DESIGN_REVIEW_AMENDMENTS.md`; no Rust source, dependencies, workflows, credentials, permissions, or runtime behavior changed. Header parent metadata now identifies exact PR #42 head `a2f159c...`.
- The amendments specify strict WebAuthn origin/embedding/client-data parsing rules (unknown members and member order tolerated; duplicate keys rejected; original `clientDataJSON` bytes preserved), separate proof layers for credential control/document binding/human approval, single configured maintainer principal, eight open implementation-planning decisions, and a 12-row adversarial acceptance matrix. Implementation remains separately gated.
- B8 UI integrity is now explicit in the acceptance matrix, including U+202E, U+2066–U+2069, and U+200B, bidi isolation, visible escape/rejection, exact digest preservation, trusted-label ordering, and block-on-ambiguity behavior. These are future tests, not completed implementation evidence; B8 remains open.
- Normative reference was verified against W3C's current Level 3 Recommendation published 25 August 2026; the document now pins the dated recommendation URI while retaining the stable publication alias. See https://www.w3.org/TR/2026/REC-webauthn-3-20260825/.
- Design structure (10 sections), exact parent metadata, required client-data and B8 markers, W3C reference, local links, and `git diff --check` **PASS**.
- The new PR #43 head and fresh exact-head Guardian CI, MSRV, CodeQL Rust/Actions, and license policy remain **PENDING / UNVERIFIED** until push/read-back.


## Incremental checkpoint — 2026-12-23: PR #43 synchronized to PR #42 expiry/parser remediation

- Starting PR #43 head 880de633d03a51fc725e7d0364d918313ecb81c9; synchronized PR #42 parent head 79f6a8d823f6d4c2bb4d6dbce6452ab4a8c0ac63.
- Advanced the branch with a normal merge commit, preserving the existing PR #43 history and incorporating PR #42's parent update. The checkpoint merge retained the PR #42/PR #41 parent-stack insertions and the full PR #43 historical suffix; no existing historical line was deleted.
- Updated PR #43 design parent metadata to the exact PR #42 head. Carried the B7 60-minute maximum remaining authorization lifetime into the design amendments, with trusted-UTC admission, checked arithmetic, no canonical-document rewriting, and immutable expiry/digest binding.
- Carried forward assertion-time expiry revalidation and added the later Slice D durable-transaction expiry recheck; expiry or uncertain trusted time must prevent a verified result or durable grant/evidence/handle.
- Added adversarial acceptance cases for expired/over-limit admission, the exact 60-minute boundary, expiry before final assertion decision, expiry before durable grant issuance, and unavailable/uncertain/inconsistent/rollback-suspect trusted time.
- Existing standards-compatible CollectedClientData rules remain in PR #43 and are also inherited from the foundational PR #42 design. No implementation, dependency, credential, renderer, database, IPC, service, or production behavior was added. B8 and B0 remain open/blocked.
- This is a documentation-only design amendment. Exact branch head, remote read-back, hosted checks, and fresh exact-head review are recorded after push. No merge authorization follows from this checkpoint.


## Incremental checkpoint — 2026-12-23: PR #43 Codex expiry-boundary follow-up

- The exact-head Codex review of PR #43 commit 4558a4b3d652943a92401b2df18fda7ca2a6e6cf completed with two P2 findings: equality at expiry needed explicit rejection tests at both assertion and durable-issuance boundaries; the durable grant itself needed a test proving its persisted expiry cannot exceed the canonical document expiry.
- Tightened the contract to require strict now_utc_ms < expires_at_utc_ms at assertion and grant issuance, with deterministic equality cases for both. Equality is expired, not valid.
- Defined the effective persisted grant expiry as the earlier of the host-configured grant TTL deadline and canonical document expiry. If the store/adapter cannot enforce that exact upper bound, issuance must be rejected. Later operations reject when now_utc_ms >= persisted_grant_expires_at_utc_ms.
- Expanded the adversarial acceptance row for assertion equality, issuance equality, requested grant TTL extending beyond document expiry, and equality at later operation use. This closes the review's identified design gaps; implementation tests remain future Slice C/D work.
- Documentation-only; no Rust source, tests, dependency, store, credential, renderer, UI, IPC, or production grant behavior was added. B8 remains open and B0 remains partial/blocked.
- Fresh exact-head CI, CodeQL, license policy and Codex review are required after the follow-up commit.

## Incremental checkpoint — 2026-12-14: PR #44 Slice B implementation plan rebase and MSRV correction

### Hosted status of current parents

- PR #41 exact head `773eb333cfa29ffbee00ba79621fc078dac02a93`: all required hosted checks **PASS** (Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, Dependabot).
- PR #42 exact head `155f01253fbbd7bfc2e25995a0ab5c5a6e7263d0`: all required hosted checks **PASS** (Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, Dependabot).
- PR #43 exact head `2216f395160fff9c39de36fdd7cd1f68db4df1e3`: Guardian CI, Rust 1.88 MSRV, CodeQL Actions, and Dependabot **PASS**; CodeQL Rust remains **IN PROGRESS** at the latest poll.

### PR #44 implementation-plan rebase and current dependency finding

- PR #44 `docs(agent): plan Phase B Slice B implementation` was rebased from its recorded old parent PR #43 head `7eb4b4e60226ce5cdae0dc8897c5100a56fd5ee7` onto updated PR #43 head `2216f395160fff9c39de36fdd7cd1f68db4df1e3`. The five PR-specific documentation commits replayed cleanly.
- New local PR #44 head before the current plan amendment/checkpoint: `78d1b36c1a5a2034b61bae0b221aa79091210402`; merge base exactly equals PR #43 head `2216f39...`.
- Unique PR #44 patch remains a single document: `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` (458 lines). No source, tests, Cargo files, dependencies, lockfile, workflows, credentials, permissions, runtime behavior, or production adapters changed.
- Updated stale plan metadata to exact PR #43 head `2216f395160fff9c39de36fdd7cd1f68db4df1e3`.
- A fresh 2026-12-14 registry/docs.rs review corrected the stale `webauthn-rs` version note. The latest listed stable release is 0.6.3, published 2026-12-10; its normalized manifest declares Rust 1.89 and MPL-2.0. Its docs describe the safe high-level `webauthn-rs` API vs the lower-level unsafe `webauthn-rs-core`, and note that the 0.6.x line uses RustCrypto for core cryptography. Guardian's current required MSRV remains Rust 1.88; therefore 0.6.3 is **incompatible with current policy** and must not be added under that MSRV.
- Version 0.5.5 declares Rust 1.88 and MPL-2.0. It is now explicitly a B0 evaluation candidate only, not approved or selected. B0 must review its complete dependency tree, crypto backend, API, vulnerabilities/advisories, license obligations, and required parser/raw-byte handling. If it is unsuitable, a separate explicit maintainer decision is required to raise Guardian's MSRV to at least 1.89 and update CI/toolchain policy before considering 0.6.3. No MSRV increase or dependency change is made by this plan amendment.
- Updated B0, unresolved-decision, and reference sections with pinned version/manifest links and the explicit MSRV decision gate. The plan still requires exact browser/origin/port/library/algorithm evidence and written approval before source or dependency changes.
- Documentation validation **PASS**: 17 level-two sections remain present; all required version/MSRV/license/B0 markers are present; no trailing whitespace; `git diff --check` passes.
- Current local plan branch is not yet pushed. Remote PR #44 remains at original head `d3448357d941c7e9e04d99e9bb7f44174bfa1cb6`. Push must use a force-with-lease against that exact old head and verify the remote SHA and PR base.

### Next actions

1. Commit the updated plan and append this checkpoint, push PR #44 with a force-with-lease against `d344835...`, verify remote head/base, and update PR metadata.
2. Poll PR #43 CodeQL Rust; do not consider the parent fully verified until successful.
3. Rebase PR #45 from recorded old parent PR #44 head `d3448357d941c7e9e04d99e9bb7f44174bfa1cb6` onto the new PR #44 head. Keep its SyntraKey/security authenticator comparison documentation-only and do not start its prototype.
4. Keep Slice B B0 blocked until browser/origin and dependency/MSRV choices are resolved with evidence and explicit approval. This plan does not authorize implementation.


## Incremental checkpoint — 2026-12-14: PR #44 Slice B implementation plan rebased onto current PR #43

### Parent and rebase reconciliation

- PR #44 was rebased from its immediately previous parent PR #43 head `2216f395160fff9c39de36fdd7cd1f68db4df1e3` onto updated PR #43 head `d120686592c24997896a0747ae73d58e9e7464a2`.
- All seven PR-specific documentation commits replayed. The only conflict was the append-only checkpoint tail; it was resolved by preserving both PR #43 and PR #44 entries. No historical checkpoint was removed or rewritten.
- Updated `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` parent design and exact-base metadata to PR #43 head `d120686...`.
- Local PR #44 head after metadata correction: `83cbc4a0f02a3df37ddadf065764edbe32932a25`; exact merge base equals PR #43 `d120686...`.

### Plan scope and validation

- Unique PR #44 patch remains documentation-only: `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` (462 lines, 17 level-two sections) and this append-only checkpoint log.
- The plan retains a gated, host-controlled WebAuthn approval ingress around the private canonical authorization document; a crate-private `VerifiedAuthorization`; separate process-local challenge lifecycle; explicit Slice C durable-storage and Slice D grant-issuance boundaries; Debian 13 target constraints; exact browser/authenticator test requirements; and a no-autonomous-authority boundary.
- It explicitly excludes production grant issuance, durable storage, repository operations, autonomous engineering authority, second-human review, and SOC 2 certification claims. No source, tests, dependencies, credentials, workflows, permissions, runtime behavior, or production integration changed.
- Structure validation: **PASS** (462 lines; 17 level-two sections); parent metadata matches PR #43; no trailing whitespace, no conflict markers, and `git diff --check` **PASS**.

### Remote handoff and sequencing

- PR #44 remote branch remains at previous head `ddc23cccba65035a5303e7b2b5668b4185468255` until a force-with-lease push is performed and read back. Its base must resolve to PR #43 new head `d120686...` before push.
- PR #43 must be pushed and pass fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions before PR #44 is pushed. The parent stack PRs #40–#42 must complete their exact-head checks in order first.
- Keep PR #44 **DRAFT**. After its parent is fixed and verified, push with a lease against old head `ddc23cc...`, verify remote/base, update PR metadata, and poll exact-head checks. Continue PR #45 only after PR #44 checks pass.
- This is a proposed implementation plan only; it does not authorize Slice B implementation, credentials, service/IPC, package changes, production authorization, or real side effects.


## Incremental checkpoint — 2026-12-19: PR #44 Slice B implementation plan rebased and WebAuthn artifact snapshot refreshed

### Parent and rebase provenance

- PR #43 is fully verified and remains **OPEN / DRAFT** at head `060bd3502bb4a51c6c01b6376ee34d3a8fc9572d`, based on PR #42 `343d1472ec33a8c2a08c774a6ea447dea325c026`. Exact-head Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license policy all **PASS**.
- PR #44 original remote head was `7193531d9e457f547e4dfd33b656cdfd2fe0e353`, with old base PR #43 head `4e653522da4ec33317f1ef706c8e87c6a4fd26cc`. The remote ref was read before rebase and matched exactly; its original branch/worktree remains preserved.
- Replayed all nine PR-specific commits from exact old base `4e653522...` onto verified PR #43 `060bd35...`. The only conflict occurred in append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; both the current PR #43 checkpoint and PR #44 historical checkpoints were retained.
- New rebased PR #44 head before this documentation/evidence update: `f32c66f26f18c490c84e9630db29a470c92fea69`; merge base exactly equals PR #43 `060bd3502bb4a51c6c01b6376ee34d3a8fc9572d`; nine PR-specific commits are present.
- Unique PR #44 patch remains documentation-only: `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` (462 lines, 17 level-two sections) and append-only `docs/DEVELOPMENT_CHECKPOINTS.md`.

### Current WebAuthn release/MSRV evidence

- On 2026-12-19, the crates.io sparse index was checked for `webauthn-rs`; 0.6.3 was the latest stable published version in the index and its published timestamp was `2026-12-10T02:08:10Z`.
- I downloaded each exact public crate archive and read its normalized `Cargo.toml` directly. `webauthn-rs` 0.6.3 declares Rust 1.89 and MPL-2.0; `webauthn-rs` 0.5.5 declares Rust 1.88 and MPL-2.0. This verifies the current compatibility boundary against Guardian's existing Rust 1.88 policy.
- The plan now records this as a **2026-12-19 artifact snapshot** and links the exact docs.rs manifests and crates.io version pages. It does not select 0.5.5; that version remains a B0 compatibility candidate only pending a full dependency, API, advisory, license, parser/raw-byte, and adversarial review. Version 0.6.3 remains incompatible under the present MSRV; any MSRV increase requires a separate maintainer decision and CI/toolchain update.
- No crate dependency, Cargo manifest/lockfile, MSRV, CI configuration, or source code was changed. No WebAuthn implementation or authenticator is approved by this evidence update.

### Design and operational boundaries retained

- Updated the plan's parent design and exact-base metadata to verified PR #43 head `060bd3502bb4a51c6c01b6376ee34d3a8fc9572d`.
- The plan remains a gated host-controlled WebAuthn approval ingress proposal around the private Slice A document. It keeps trusted UI/display, exact origin/RP, bootstrap/IPC identity isolation, fake-store contract, revocation, parser and rate limits, and fail-closed behavior explicit.
- It continues to exclude production grant issuance, durable storage, real repository/operation adapters, agent-controlled approval/enrollment/recovery, autonomous engineering authority, and any SOC 2 certification claim. Implementation still requires explicit approval and evidence at the separate Slice B gate.
- Older December 14 PR #44 checkpoints are retained as historical records. This December 19 checkpoint supersedes their prior parent/head/status and dependency snapshot.

### Document validation

- Structure validation — **PASS** (462 lines; 17 level-two sections).
- Relative Markdown links — **PASS** (all relative links resolve).
- `git diff --check` — **PASS**.
- `cargo fmt --all -- --check` — **PASS** (no Rust files changed).
- Rust checks are inherited from verified parent PR #43 `060bd35...`; PR #44 contains no Rust source/tests.

### Remote handoff

- This PR #44 head remains local until final document checks pass. Before pushing, verify remote branch still points to exact old head `7193531d9e457f547e4dfd33b656cdfd2fe0e353`; use `--force-with-lease` against that SHA and read back both branch head and PR base.
- Keep PR #44 **OPEN / DRAFT**. Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license policy must pass before rebasing PR #45.
- PR #45 is prepared from its exact old head `51c50936fe3684422331556879858cb6a5fe231c`, based on old PR #44 `7193531...`; do not rebase until the new PR #44 head is pushed and its hosted checks pass. Preserve its current PARTIAL / BLOCKED B0 status and do not start SyntraKey prototype work.

## Incremental checkpoint — 2026-12-20: PR #44 Slice B implementation plan aligned to current PR #43

### Parent verification and rebase provenance

- PR #43 exact head `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc` was freshly checked before this rebase. Guardian CI, CodeQL, and third-party License Policy all completed with **success** on that exact commit. PR #43 remains **OPEN / DRAFT / UNMERGED**.
- PR #44 remote branch was verified at its exact recorded pre-rebase head `7c6b2f3952645fc6412fb4c8697e5207d727f1b2`; its GitHub base was PR #43 exact head `1f9086e...`. The isolated local worktree was clean before mutation.
- The PR #44 branch had exact old merge base `060bd3502bb4a51c6c01b6376ee34d3a8fc9572d`. Replayed all 10 PR-specific commits onto PR #43 exact head `1f9086e...`. The sole conflict was the append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; retained both the current PR #43 December 20 localhost session-isolation checkpoint and PR #44's historical December 14 checkpoint. No feature-plan conflict occurred and no historical checkpoint was removed.
- Local rebased PR #44 head before this checkpoint amendment: `53c27f03a54ffc00f974486779593f6faac620b7`; merge base exactly equals PR #43 `1f9086e...` and 10 PR-specific commits are present.
- Updated the plan's `Parent design` and `Exact base commit` metadata to exact PR #43 head `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc`.

### Scope and validation

- Unique PR #44 content remains documentation-only: `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` and this append-only checkpoint log. No Rust source/tests, Cargo files, dependencies, lockfiles, credentials, workflows, permissions, runtime behavior, authenticator integration, storage, UI, service, IPC, or production grant issuance changed.
- The Slice B implementation plan remains proposed and gated. It does not select/approve a WebAuthn dependency, authorize credentials or authenticator ceremonies, authorize source implementation, or make a SOC 2 certification claim.
- PR #43's localhost cookie-port-isolation and exact-origin requirements are now the direct parent acceptance baseline for this plan. The candidate non-ambient session proof remains unselected pending security review; the approval HTTP surface must remain disabled/non-authorizing if no defensible session boundary is proven.
- Structure/content checks, relative Markdown links, `git diff --check`, no-conflict-marker scan, and outgoing privacy review must pass before push. PR #44 requires fresh exact-head hosted checks after the force-with-lease push; old-head checks do not count.
- PR #44 remains **OPEN / DRAFT / UNMERGED**. PR #45 is not to be rebased until this new PR #44 head passes its exact-head hosted checks.

## Incremental checkpoint — 2026-12-20: PR #44 localhost cookie-session wording reconciled

- During the ordered design audit, found one stale sentence in §4.2 of the PR #44 implementation plan recommending “secure session-cookie attributes”. That wording conflicted with PR #43's explicit requirement that cookies MUST NOT authenticate an approval session on the shared `localhost` host because cookies are not port-isolated.
- Replaced the ambiguous sentence with explicit no-cookie requirements: the service must neither set nor accept HTTP cookies as approval-session credentials or other security-sensitive session boundaries, regardless of cookie attributes.
- Clarified that the PR #43 non-ambient Authorization-header session proof is still only a candidate; delivery/lifetime/rotation/revocation/browser-memory/cross-origin behavior require focused review and adversarial tests. If it cannot be demonstrated safe, the HTTP approval surface remains disabled/non-authorizing; there is no cookie fallback.
- PR #44 before this correction: exact head `7083de33a674ec92689132df8cbf142cbf1f56cf`, based on PR #43 `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc`; remote head was re-read and matched exactly before mutation. The current change is documentation-only, with no Rust/tests/dependencies/runtime/credential/permission changes.
- This correction is a consistency repair, not implementation approval. PR #44 remains OPEN / DRAFT / UNMERGED; PR #45 must be rebased onto the resulting new PR #44 head only after exact-head hosted checks pass.


## PR #44 current-parent rebase and dependency/MSRV gate refresh — 2026-12-22

- PR #43's final pushed head is `880de633d03a51fc725e7d0364d918313ecb81c9`; PR #44 was replayed from its previous parent `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc` onto that exact head. Twelve PR-specific commits replayed; the only conflict was append-only checkpoint history, with both parent and historical PR #44 evidence retained.
- Unique functional change remains the single implementation-plan document `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`; no Rust source, tests, Cargo files, dependencies, workflow, credential, permission, or runtime changes.
- Header metadata now identifies exact parent PR #43 head `880de633...`. The first release target is explicitly Debian 13 Trixie; the current development host must not be treated as proof of that platform until the acceptance tests run on Debian 13.
- Dependency gate remains fail-closed. Exact 0.6.3 and 0.5.5 package archive inspection recorded 2026-12-19 found 0.6.3 declares Rust 1.89/MPL-2.0 and 0.5.5 declares Rust 1.88/MPL-2.0. A current docs.rs release-list recheck on 2026-12-22 still lists 0.6.3 (published 2026-12-10) as latest stable. Thus 0.6.3 cannot be added under current Rust 1.88 MSRV; 0.5.5 is only an evaluation candidate pending full dependency/API/advisory/license/parser audit. Raising MSRV requires separate maintainer approval and CI/toolchain policy changes.
- The 17-section plan still excludes production implementation, credentials, dependencies, SQLite, WebAuthn ceremonies, production grants, and repository side effects. It preserves unresolved browser/origin/port/library/algorithm/IPC/package decisions until B0 evidence exists.
- Documentation structure, exact metadata, Debian target statement, 0.6.3/0.5.5 version/MSRV/license gates, local links, and `git diff --check` **PASS**.
- New PR #44 head and fresh hosted Guardian CI, MSRV, CodeQL Rust/Actions, and license checks remain **PENDING / UNVERIFIED** until push/read-back.

## PR #44 second-pass B8 presentation-integrity amendment — 2026-12-22

- Independent review found that the implementation plan's UI-integrity test row described bidi/invisible formatting generically but did not explicitly carry forward PR #43's B8 adversarial vectors and canonical-byte preservation invariant.
- Tightened §9 and the adversarial matrix to require U+202E, U+2066–U+2069, and U+200B cases; inert text rendering; bidi isolation from trusted labels; visible escaping or rejection; proof that trusted labels/scope cannot be visually reordered or concealed; and byte-for-byte plus digest equality before/after presentation. The renderer must use a separate presentation representation and cannot normalize, strip, rewrite, or serialize a replacement AuthorizationDocument.
- If the supported browser/rendering engine cannot meet the B8 invariant, the approval service remains non-authorizing. This is a testable acceptance gate, not a claim that the plan has already passed those tests.
- Documentation-only. No Rust source/tests, dependencies, Cargo files, runtime, credentials, permissions, authenticator, or approval service changed. No physical FIDO2 test or enrollment is implied.
- Local validation for the exact PR #44 head: git diff --check PASS; Markdown link check PASS; required B8 vector/invariant assertions PASS; exact parent remains PR #43 880de633d03a51fc725e7d0364d918313ecb81c9. No Rust tests rerun because Rust source and tests are unchanged.
- Hosted checks must run on the new exact head. PR #44 remains OPEN / DRAFT / UNMERGED, and no Slice B implementation is authorized by this documentation update.


## Incremental checkpoint — 2026-12-23: PR #44 synchronized to PR #43 strict expiry contract

- Starting PR #44 head fcf54f3e9622137e280e4777635f00d183482ab0; synchronized PR #43 parent head be0a0e17b5340e90895461a0b924e2db562be0e2.
- Advanced by a normal merge commit, preserving PR #44 history and incorporating PR #43's parent-stack changes. The append-only checkpoint merge retained the parent insertions and the complete PR #44 checkpoint suffix.
- Updated the implementation-plan parent design and exact base references to PR #43's current head.
- Added B7 first-admission policy: trusted UTC, checked arithmetic, a maximum 60-minute remaining lifetime, no canonical-document rewriting, and exact expiry/digest binding.
- Specified strict equality rejection after assertion verification at the process-local serialization boundary and again inside the later Slice D durable grant transaction. The effective grant expiry is the earlier of host grant TTL and canonical document expiry; reject if the adapter/store cannot enforce it. Every later operation rejects at or after persisted grant expiry.
- Added deterministic acceptance cases for TTL exact boundary and +1 ms, trusted-time failure, equality at both authorization boundaries, expiry between assertion and grant, grant-TTL overrun, and equality during later operation use.
- Documentation-only change; no WebAuthn dependency, source, tests, authenticator, credentials, renderer, database, IPC, service, or production grant logic added. B8 remains open; B0 remains partial/blocked.
- Exact head, remote read-back, unique diff, and fresh hosted checks/Codex review are recorded after push. No merge authorization follows.


## Incremental checkpoint — 2026-12-23: PR #44 exact-head Codex acceptance follow-up

- Codex reviewed PR #44 head 896bc160a05c8135a4de9b4a7d69bf8196c9f027 and reported three P2 acceptance gaps: trusted-time inconsistency/rollback was not explicitly enumerated; origin/embedding rejection vectors from PR #43 were missing from the implementation matrix; and localhost cross-port cookie plus missing/stale/wrong-session proof rejection cases were not explicit.
- Expanded the B7 matrix to cover unavailable, uncertain, inconsistent, and rollback-suspect trusted UTC at admission, post-assertion serialization, durable grant issuance, and later operation use. All must fail closed with no result, grant, evidence, or handle as applicable.
- Added an Origin/embedding row for crossOrigin=true, non-boolean crossOrigin values, any topOrigin member, iframe/embedded-client attempts, and origin near-misses.
- Expanded Session/CSRF acceptance to cover cookies sent from a second localhost port regardless of attributes, ambient cookies without an explicit proof, missing/stale/expired/wrong-session/wrong-request/wrong-principal/wrong-document Authorization proofs, and cross-origin form/navigation without the explicit Authorization header.
- These are deterministic implementation acceptance requirements; they do not claim that the session proof, approval service, trusted clock, or WebAuthn implementation exists. Documentation-only; no source, dependencies, credentials, or runtime behavior changed.
- Fresh exact-head CI, CodeQL, license policy, and Codex review are required after this follow-up.




## Incremental checkpoint — 2026-12-14: PR #45 SyntraKey foundation assessment rebased onto current Slice B plan

### Parent and branch reconciliation

- PR #45 `docs(agent): add SyntraKey authenticator foundation assessment` was rebased from its recorded remote head `9e27e2500e1f6b3a02a2bea9cabd8d4e3df5f787` onto the updated PR #44 implementation-plan head `ddc23cccba65035a5303e7b2b5668b4185468255`.
- The rebase paused on the SyntraKey amendment because PR #44 had independently updated the WebAuthn candidate evidence from 0.6.2 to 0.6.3/0.5.5. The conflict was resolved by retaining the newer PR #44 MSRV evidence and preserving PR #45's separate authenticator-role, candidate, UHID, ClientPIN, and licensing assessment. The existing rebase was continued; it was not restarted.
- Rebased PR #45 head before this append-only checkpoint: `d1aa01b2aabb33e54db7b957de3362813e91f02a`. The replayed SyntraKey amendment is `50d4b7c`; the rebased assessment document is retained in the same PR diff.
- Exact base: `architecture/phase-b-slice-b-implementation-plan` at `ddc23cccba65035a5303e7b2b5668b4185468255`.
- Original remote PR #45 head remains `9e27e2500e1f6b3a02a2bea9cabd8d4e3df5f787` until a force-with-lease push is completed and read back.

### Conflict-resolution result and scope

- `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` now records the latest observed `webauthn-rs` 0.6.3 release as Rust 1.89/MPL-2.0 and incompatible with Guardian's current Rust 1.88 MSRV; 0.5.5 remains a Rust-1.88-compatible B0 evaluation candidate only. Neither version is selected or approved, and no MSRV increase is authorized.
- The same plan retains the distinct SyntraKey authenticator role and its separate B0 gates: exact browser-to-UHID interoperability, external/roaming classification, CTAP2 ClientPIN, actual UP/UV behavior, physical-key comparison, and explicit licensing/foundation decision. `soft-fido2` remains an AGPL-3.0 reference, not an approved dependency; `passkey-rs` remains a permissive reference with the documented UHID/ClientPIN gaps.
- The unique PR #45 feature diff is documentation-only: `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` and `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`. This checkpoint adds `docs/DEVELOPMENT_CHECKPOINTS.md` as the append-only operator log.
- No source, tests, dependencies, lockfiles, credentials, workflows, package configuration, permissions, runtime behavior, approval service, or SyntraKey prototype changed. No B0 implementation, production authority, merge, release, or SOC 2 certification is authorized by this documentation checkpoint.

### Verification and next gate

- Rebase completed successfully; no unresolved index entries or conflict markers remain.
- `git diff --check` against the updated PR #44 base: **PASS**.
- Relative Markdown link validation on the two feature documents: **PASS** (2 files checked, 0 missing relative links).
- Rust format/check/test/Clippy were not rerun because this PR changes documentation only; no Rust source or dependency changed.
- Fresh exact-head hosted Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and Dependabot checks are required after push. The historical Guardian CI run on old head `9e27e25` is not evidence for the rebased head.
- Keep PR #45 **DRAFT**. Push only with a force-with-lease against old remote head `9e27e2500e1f6b3a02a2bea9cabd8d4e3df5f787`, verify the remote read-back and PR base, then poll exact-head checks. Keep all B0 implementation decisions and SyntraKey adoption separately gated.


## Incremental checkpoint — 2026-12-14: PR #45 SyntraKey amendment rebased onto current PR #44

### Parent and rebase reconciliation

- PR #45 was rebased from its immediately previous parent PR #44 head `ddc23cccba65035a5303e7b2b5668b4185468255` onto updated PR #44 head `1d8d80781265ff60ee3be35f101aba4a10951646`.
- All four PR-specific commits replayed. The only conflict was the append-only checkpoint tail; it was resolved by retaining the updated PR #44 implementation-plan checkpoint and prior PR #45 SyntraKey checkpoint. The plan document auto-merged; no historical checkpoint was deleted or rewritten.
- Updated the plan's parent implementation-plan metadata to PR #44 `1d8d807...`, while retaining the separate design basis PR #43 `d120686...`.
- Updated the SyntraKey assessment parent checkpoint to PR #44 `1d8d807...` and recorded an evidence refresh date of 2026-12-14.
- Local PR #45 head after metadata/evidence refresh: `d12e1a92376cdf3eb0a63eac00592ebb64fe6e5c`; exact merge base equals PR #44 `1d8d807...`.

### Evidence and scope

- The plan continues to distinguish Guardian as WebAuthn RP, browser as WebAuthn client, and SyntraKey as a separate FIDO2/CTAP2 authenticator. Linux UHID remains a candidate integration path, not a verified platform claim.
- The refreshed assessment records `webauthn-rs` 0.6.3 as the latest observed RP candidate (Rust 1.89, MPL-2.0) and 0.5.5 as a Rust-1.88-compatible evaluation candidate only. Neither is approved or selected. Guardian's current MSRV remains Rust 1.88; any increase requires a separate maintainer decision and CI/toolchain change.
- SyntraKey implementation remains blocked pending explicit licensing, protocol completeness, actual UP/UV and ClientPIN semantics, browser-to-UHID interoperability, credential/key protection, service boundary, packaging, and independent review gates. `soft-fido2` remains an AGPL-3.0 reference, not an approved dependency; `passkey-rs` remains a permissive reference with documented virtual-UHID/ClientPIN gaps.
- Unique PR #45 patch remains documentation-only: `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`, `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`, and this append-only checkpoint log. No source, tests, dependencies, credentials, workflows, permissions, runtime behavior, SyntraKey prototype, or production integration changed.

### Validation and remote handoff

- `git diff --check` **PASS**; no conflict markers or trailing whitespace; relative Markdown link validation **PASS**.
- Rust gates were not rerun because this rebase and evidence refresh change documentation only. The earlier exact PR #45 head `3d26752...` had Guardian CI and CodeQL pass, but those results do not apply to this new head.
- PR #45 remote branch remains at previous head `3d26752c158ce9891aaf03e5f5f5ef59cd803131` until a force-with-lease push is performed and read back. Its base must resolve to PR #44 new head `1d8d807...` before push.
- PRs #40–#44 must be pushed and pass fresh exact-head hosted checks in order before PR #45 is pushed. Keep PR #45 **DRAFT**; no authenticator dependency, implementation, merge, release, or production authorization is approved.


## Incremental checkpoint — 2026-12-14: PR #45 pushed against verified PR #44 parent

### Exact state and parent verification

- PR #44 exact head `1d8d80781265ff60ee3be35f101aba4a10951646` is the current parent. Its fresh hosted Guardian CI run #376 passed stable format/check/test/Clippy and Rust 1.88 MSRV; CodeQL run #97 passed Rust and Actions.
- PR #45 was rebased onto that exact parent. Local worktree `/tmp/syntra-guardian-pr45-rebased` is clean; local branch `review/pr45-rebased-checkpoint` has exact head `ec93568b56d72410e829243c9747610c4f760d06` before this checkpoint append. Merge-base and `git diff --check` passed.
- The unique PR #45 patch at that checkpoint contains only `docs/DEVELOPMENT_CHECKPOINTS.md`, `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`, and `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`.
- Before push, remote branch `architecture/syntrakey-foundation-b0-amendment` was read as old head `3d26752c158ce9891aaf03e5f5f5ef59cd803131`. A force-with-lease push succeeded and `git ls-remote` read-back exactly matched `ec93568b56d72410e829243c9747610c4f760d06`.
- PR #45 metadata was refreshed: base branch `architecture/phase-b-slice-b-implementation-plan`, base SHA `1d8d80781265ff60ee3be35f101aba4a10951646`, head SHA `ec93568b56d72410e829243c9747610c4f760d06`; PR remains open and draft. No unresolved review threads were returned.

### Fresh hosted verification for PR #45

- Exact-head Guardian CI run #377 (`49346897631`) and CodeQL run #98 (`49346897622`) were created for head `ec93568b56d72410e829243c9747610c4f760d06`.
- At checkpoint time, stable format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions were all **IN PROGRESS**. These are the required exact-head gates; parent checks are not substitutes.
- This checkpoint is documentation-only. No source, tests, dependencies, lockfiles, credentials, workflows, permissions, runtime behavior, SyntraKey prototype, production integration, merge, or release changed or was authorized.
- Keep PR #45 **DRAFT**. Poll the exact-head runs above; if any fail, inspect the failing job and make only a minimal, verified correction. Do not advance to implementation or merge without separate approval.


## Incremental checkpoint — 2026-12-14: SyntraKey assessment stale decision-record correction

### Audit finding and correction

- A second review of PR #45's complete SyntraKey assessment found three stale references in its final decision/evidence section: an obsolete \`webauthn-rs\` 0.6.2 label, a source link to 0.6.2, and a next-work statement saying the role distinction still needed to be added to the Slice B plan.
- Corrected the decision record to state that 0.6.3 is not approved because it declares Rust 1.89 while Guardian remains on Rust 1.88; 0.5.5 remains a B0 evaluation candidate only. Updated source references to 0.6.3 and 0.5.5 manifests.
- Corrected the next-work statement: the RP/client/authenticator role distinction and SyntraKey gates are already incorporated in the Slice B plan. Remaining work is read-only B0 compatibility preflight; no dependency, prototype, cryptographic code, service, packaging, or production integration is authorized.
- A targeted stale-reference scan found no remaining \`webauthn-rs 0.6.2\` decision/source references or obsolete "incorporate the role distinction" instruction.

### Verification and hosted-check handoff

- Before this correction, PR #45 head \`133af1397995477ebfe9066f470edc80486b2d2a\` had Guardian CI run #378 stable and Rust 1.88 jobs **PASS**, CodeQL Actions **PASS**, and CodeQL Rust **IN PROGRESS**. Those results do not apply to the correction commit that follows.
- The correction is documentation-only. \`git diff --check\` and relative-link validation for both feature documents pass; exact parent remains PR #44 \`1d8d80781265ff60ee3be35f101aba4a10951646\`.
- Push only with a force-with-lease against the recorded current remote head \`133af1397995477ebfe9066f470edc80486b2d2a\`, verify the remote SHA, then require fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions before considering PR #45 complete.
- PR #45 remains **DRAFT**. No implementation or merge is authorized.


## Incremental checkpoint — 2026-12-14: B0 read-only compatibility preflight (partial; blocked)

### Branch, parent, and preservation

- PR #45 branch: architecture/syntrakey-foundation-b0-amendment. Local worktree: /tmp/syntra-guardian-pr45-rebased; local review branch: review/pr45-rebased-checkpoint.
- Exact PR #45 head before this documentation checkpoint: e3b18d17e226e67a0954f183ed730bb437e4e743. Exact PR #44 parent: 1d8d80781265ff60ee3be35f101aba4a10951646. The merge-base of the local PR #45 HEAD and that exact parent equals the parent SHA.
- The local branch ref for the parent name was stale at d3448357d941c7e9e04d99e9bb7f44174bfa1cb6, but git ls-remote confirmed the actual GitHub base branch at 1d8d80781265ff60ee3be35f101aba4a10951646. The exact SHA was used for validation; no rebase or branch-ref rewrite was performed.
- Before this documentation update, PR #45 exact head e3b18d17e226e67a0954f183ed730bb437e4e743 had Guardian CI run #379 stable and Rust 1.88 jobs PASS and CodeQL run #100 Rust and Actions jobs PASS. These results apply only to that prior head; the new documentation commit requires fresh exact-head checks.
- The primary checkout at `~/syntra_guardian` remains on docs/g3-4-installation-packaging at 188cb7107de1345e62d4669d26aaa6775ba0ad69, ahead 13/behind 46 versus origin/main, with previously existing untracked G3 evidence directories. It was not modified, reset, cleaned, or switched. All existing worktrees and untracked evidence were preserved.

### Verified host and browser observations

- Connected host: Linux Mint 22.3 Zena (Ubuntu Noble base), x86_64, kernel 7.0.0-44-generic. This is not the intended Debian 13 Trixie first-release target; Debian 13 package/browser/runtime verification remains outstanding.
- Host Rust/Cargo: 1.99.1. Installed rustup toolchains: stable 1.99.1 and 1.85.0. Rust 1.88 is not installed locally.
- Firefox 162.0, package 162.0+linuxmint1 from the Linux Mint Zena upstream repository.
- Google Chrome 159.0.8154.58, package 159.0.8154.58-1 from Google's stable APT repository.
- A static no-secret page was served only on 127.0.0.1:18765. Both browsers were run headless and reported isSecureContext=true, PublicKeyCredential available, navigator.credentials available, and create/get methods present. The platform-authenticator availability API returned false in both headless runs; this does not establish platform-authenticator availability in a normal interactive desktop session.
- No navigator.credentials.create() or navigator.credentials.get() call was made. No credential, account, challenge, registration, assertion, or authenticator ceremony was created or attempted. This probe establishes API presence and loopback secure-context treatment only.

### UHID readiness and interoperability

- /dev/uhid exists as character device 10:239, owner/group root:root, mode 0600. The installed kernel config reports CONFIG_UHID=m and CONFIG_HIDRAW=y; modinfo locates uhid.ko.zst, but /sys/module/uhid and /sys/class/misc/uhid were absent during inspection, so the module was not loaded.
- /dev/hidraw0 and /dev/hidraw1 are root-only mode 0600. No geckodriver, chromedriver, Selenium, or Playwright was found.
- No UHID virtual authenticator was created or exposed, and no browser-to-UHID test was attempted. External/roaming classification, CTAP HID/CTAP2, ClientPIN, real UP/UV, cancellation, and physical FIDO2 key comparison remain untested. Device permissions and kernel state were not changed.

### RP candidate resolution and build blocker

- A separate scratch project under ~/.syntra-guardian/b0-preflight-20261214/webauthn-rs-0.5.5-resolution pinned webauthn-rs exactly to 0.5.5. Guardian Cargo.toml, Cargo.lock, source, CI, and configuration were not changed.
- Cargo resolved 101 dependency packages for x86_64-unknown-linux-gnu with incompatible-rust-versions fallback. No dependency that declared rust-version declared a value above 1.88; 13 packages omit rust-version. webauthn-rs and webauthn-rs-core 0.5.5 declare Rust 1.88 and MPL-2.0. All 101 resolved packages exposed license metadata, but no legal licence compatibility decision was made.
- The normal dependency graph includes webauthn-rs-core 0.5.5 and OpenSSL (openssl 0.10.82, openssl-sys 0.9.118). A cargo check attempt using host Rust 1.99.1 stopped in openssl-sys because the host has OpenSSL runtime 3.0.13 but lacks libssl-dev and openssl.pc. No system package was installed. This is an environment prerequisite blocker, not a Rust compilation failure finding.
- cargo-audit is not installed, so no full RustSec audit of the 101-package graph was performed. The reviewed upstream GHSA-22w3-693w-x895 affects webauthn-rs-core/webauthn-authenticator-rs through 0.5.4 and is patched in 0.5.5; the reported origin-suffix issue concerns subdomain-origin allowance, disabled by default. This single advisory check is not a full graph audit.
- No actual Rust 1.88 build was run because that toolchain is not installed. The 13 dependencies without declared rust-version remain unverified for MSRV compatibility.

### Evidence and integrity

- Evidence directory: ~/.syntra-guardian/b0-preflight-20261214/.
- SHA-256: localhost probe HTML b595386b5289d4c2743c7337e1475234a00ed956beefd310dc3049bea4a2274c.
- SHA-256: Chrome DOM output 6753ae4e5ad69d7f43c19e9497bb727c8cfca606eae2ffb8efa34547e1983f27.
- SHA-256: Firefox screenshot 54656504428d0485b018b83264bd70085eea1f38aee27e070fee2891cc957d0c.
- SHA-256: isolated Cargo.lock 611005c86b1b628df302c93d13abc65c57bfda55ff18e0dfc21c79a86ee303b9.
- SHA-256: Cargo metadata 750e63981e3926ba9d37cba427b704d9f8f60ad12e0052cb5f4200536435bf19.
- SHA-256: normal dependency tree b9e64f9180069c1b69a4eeea227db412244ba21618830eded3f50c9c0f6d2454.
- SHA-256: failed cargo-check log 2a4c1ec2403e64e29d39bb45707812aeab21073ca25f747a32744f0b128d7963.

### Documentation correction and validation

- During the local documentation edit, an intermediate script accidentally wrote the assessment text into the implementation-plan path. This was detected before commit or push. The plan was restored from the exact verified PR #45 HEAD e3b18d17e226e67a0954f183ed730bb437e4e743, then the intended plan changes were reapplied separately. The file headers and paths were rechecked; no remote state was affected.
- Intended changes are documentation-only: this checkpoint log, PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md, and SYNTRAKEY_FOUNDATION_ASSESSMENT.md. No Guardian source, tests, dependencies, lockfiles, credentials, package configuration, runtime behavior, GitHub permissions, branch protection, or rulesets changed.
- B0 result: PARTIAL / BLOCKED. The localhost API/secure-context probe and dependency resolution are recorded, but the actual dependency build, Rust 1.88 verification, full advisory scan, exact-byte/parser/API review, Debian 13 matrix, real WebAuthn ceremonies, and browser-to-UHID interoperability remain incomplete.
- Keep PR #45 DRAFT and unmerged. The 0.5.5 candidate remains unselected and unapproved; 0.6.3 remains incompatible with the current Rust 1.88 MSRV. The B0 gate remains closed. No SyntraKey prototype, custom CTAP/cryptography, service, packaging, or production integration is authorized.
- Before pushing this checkpoint, re-read the exact remote feature-branch head and use a force-with-lease against e3b18d17e226e67a0954f183ed730bb437e4e743. Verify remote SHA, PR base/head, and draft state. Require fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions after push.


## Incremental checkpoint — 2026-12-14: exact webauthn-rs 0.5.5 API and client-data parser review

### Exact source and isolated parser test

- The 0.5.5 crates were downloaded by the isolated scratch dependency resolution; review used the exact local registry sources for webauthn-rs 0.5.5, webauthn-rs-core 0.5.5, and webauthn-rs-proto 0.5.5.
- The candidate lockfile resolves serde_json 1.0.157. A separate scratch parser probe pinned webauthn-rs-proto exactly to 0.5.5 and serde_json to the same resolved 1.0.157; it compiled and ran without depending on OpenSSL.
- Parser results: a unique unknown top-level field was accepted; duplicate recognized fields type and challenge were rejected; a duplicate unknown top-level field was accepted and the last value was retained in the flattened unknown_keys map. This is a concrete failure against Guardian's blanket duplicate-key rejection requirement.
- Source inspection found that the RP core retains the original clientDataJSON bytes and computes the client-data hash over those original bytes. Exact-byte hashing is therefore present in this version's source path; it does not fix the duplicate-unknown-key acceptance.
- SHA-256 of parser probe log: b843e3fdca8b25ac12b7bcae11de8fb1886ca3f5c8d3d7dd134e91fea34d0cf2.
- SHA-256 of parser probe Cargo.lock: 751f68c669e92ebc303b3cd5829f5789f9228b05aac846e6ecc141660484c8e5.
- SHA-256 of parser probe source: 797798dae8e282c6b4b61fb231ac5aeb6f2678473f95eb95146b630fec60c30f.

### Required-UV API distinction

- The generic high-level start_passkey_registration path sets UserVerificationPolicy::Required, authenticator_attachment(None), and require_resident_key(false). The corresponding start_passkey_authentication path also requests Required. The source documentation describes passkeys as supporting any cryptographic authenticator, including security keys. This is a plausible high-level route for a future external FIDO2 authenticator without forcing platform attachment or resident keys, but real virtual-USB behavior remains untested.
- The specialized start_securitykey_registration and start_securitykey_authentication paths set UserVerificationPolicy::Preferred by default; only the opt-in dangerous user-presence-only feature changes that to Discouraged_DO_NOT_USE. The source documentation says security-key UV is not guaranteed. Do not use these helpers for Guardian's mandatory-UV single-ceremony authorization design without a separately proven enforcement strategy.
- No source, dependency, or API implementation was changed. These are evaluation findings only.

### Environment and next gate

- Read-only inspection found no Docker, Podman, nerdctl, Distrobox, systemd-nspawn, or debootstrap executable. There is no discovered local disposable Debian 13 container path on this rig.
- APT lists libssl-dev 3.0.13-0ubuntu3.18 as available, but it remains uninstalled. cargo-audit remains unavailable. No system package or tool was installed.
- B0 remains PARTIAL / BLOCKED. Before 0.5.5 can be considered, Guardian needs a strict bounded duplicate-key pre-validation strategy, full dependency advisory scan, a reproducible Rust 1.88 build, and exact Debian 13/browser and authenticator interoperability evidence. The generic passkey helper path and security-key helper limitation must be covered by named tests if the candidate proceeds.
- Keep PR #45 DRAFT and unmerged. No candidate dependency is selected, no parser implementation is authorized, and no Slice B/SyntraKey implementation is authorized by this checkpoint.


## Incremental checkpoint — 2026-12-14: local rig and GitHub state reconciliation

### Connection and preservation

- Desktop Commander device `local workstation` (device identifier redacted) reconnected and accepted read-only inspection commands.
- The primary checkout remains `~/syntra_guardian`, branch `docs/g3-4-installation-packaging`, HEAD `188cb7107de1345e62d4669d26aaa6775ba0ad69`. Its configured upstream is `origin/main` (SHA `19c1bed9b2a1f3f70e47ab12cf902efed9cb21e2`); after a non-pruning `git fetch origin`, it remains 13 commits ahead and 46 behind that mainline reference. The same local HEAD is also present at `origin/docs/g3-4-installation-packaging`; the local branch's upstream configuration was not changed.
- Six pre-existing untracked G3 evidence paths remain untouched: `.g3-resource-repeat-current`, `g3-incomplete-input-20261206-060317/`, `g3-live-reviews-20261206-054250/`, `g3-patch-budget-20261206-063220/`, `g3-repeat-20261206-055544/`, and `g3-resource-repeat-20261206-074514/`.
- The primary checkout was not switched, rebased, reset, cleaned, committed, or otherwise modified. No untracked evidence was moved or deleted.
- The earlier statement that `/tmp/syntra-guardian-pr45-rebased` was absent was incorrect: Git worktrees use a `.git` file, not necessarily a `.git` directory. The worktree exists and is registered; no replacement worktree was created.

### Ordered Slice B worktree and GitHub reconciliation

- PR-specific worktrees #42–#45 all exist, are clean, and have exact local HEAD = configured remote feature-branch SHA:
  - PR #42: `be0ec7be7f77a96cbd7734b5a80b7084a85f6213`.
  - PR #43: `d120686592c24997896a0747ae73d58e9e7464a2`.
  - PR #44: `1d8d80781265ff60ee3be35f101aba4a10951646`.
  - PR #45: `9b990ab68fc86455c3b35fa88563486fe4f90a20`.
- PR #45's exact base is PR #44 head `1d8d80781265ff60ee3be35f101aba4a10951646`; the local merge-base equals that SHA. The remote feature branch and local PR #45 worktree were unchanged during reconciliation.
- GitHub confirms PRs #42–#45 remain open, draft, unmerged, and mergeable. Their unique diffs are documentation-only. Exact-head Guardian CI and CodeQL runs completed successfully for all four PRs: #42 runs #374/#95; #43 #375/#96; #44 #376/#97; #45 #381/#102. No unresolved review threads were returned for these PRs.
- PR #45's three changed files remain `docs/DEVELOPMENT_CHECKPOINTS.md`, `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`, and `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`. No PR, branch, or worktree was merged, rebased, or rewritten during this reconciliation.
- Later repository history was checked rather than conflated with the B0 stack: PR #73 is merged; PR #74 and #75 are merged; PR #72 is closed without merge. Their separate documentation worktrees/branches were left untouched. The active B0 handoff remains PR #45 atop the exact PR #44 plan.

### Current read-only host observations

- Host remains Linux Mint 22.3 Zena, x86_64, kernel `7.0.0-44-generic`; this is not the Debian 13 Trixie release target.
- Host Rust and Cargo are `1.99.1`; Firefox is `162.0`; Google Chrome is `159.0.8154.58`.
- `cargo audit` is unavailable. `libssl-dev` is not installed; `pkg-config` cannot find OpenSSL and `/usr/include/openssl/ssl.h` is not readable. The previously recorded isolated candidate build blocker therefore remains.
- `/dev/uhid` exists as a character device owned by `root:root`, mode `0600`. No device permissions or kernel configuration were changed.
- The existing B0 evidence directory and parser probe outputs remain present. Browser profile contents were not inspected or copied; no credentials or private browser data were included in this checkpoint.

### B0 decision and next gate

- The exact `webauthn-rs 0.5.5` parser finding remains blocking: duplicate unknown top-level client-data keys are accepted. No candidate dependency is selected or approved; no parser implementation, SyntraKey prototype, or Slice B implementation is authorized.
- B0 remains **PARTIAL / BLOCKED** pending a bounded strict duplicate-key pre-validation strategy, reproducible Rust 1.88 verification, a complete dependency advisory scan, Debian 13/browser matrix, and actual browser-to-UHID/UP/UV interoperability evidence.
- No system package was installed, no device permission was changed, and no system service/container runtime was installed. Before installing `libssl-dev` or `cargo-audit`, inspect the package transaction and obtain explicit confirmation for those system-level changes. Do not install additional packages or broaden device access without separate approval.
- PR #45 remains **DRAFT** and unmerged. This checkpoint is documentation-only; it authorizes no dependency adoption, implementation, release, or production-security claim.


## Incremental checkpoint — 2026-12-14: RustSec audit and local tooling progress

### Local audit tooling

- The rig connection remained available. The user-level install `cargo install --locked cargo-audit --version 0.23.0` completed successfully; installed binary reports `cargo-audit-audit 0.23.0` at `~/.cargo/bin/cargo-audit`. No system package, privilege escalation, or Rust toolchain was installed or changed by this operation.
- The first `cargo audit --no-fetch` attempt was intentionally non-networked and could not run because the advisory database had not yet been initialized. It did not produce an audit result. The subsequent normal `cargo audit` fetched the official RustSec advisory database and completed successfully.
- RustSec advisory database revision: `7cd1422bbafa6933e799b7fe817d744cbf946ead`; database working tree was clean. The database reported 1,645 loaded security advisories at scan time.

### Candidate dependency audit

- Audited the isolated `webauthn-rs 0.5.5` evaluation lockfile at `~/.syntra-guardian/b0-preflight-20261214/webauthn-rs-0.5.5-resolution/Cargo.lock`; no Guardian source, manifest, lockfile, or runtime configuration was changed.
- `cargo audit` completed with exit code 0 and scanned 118 crate dependencies. Machine-readable output reports `vulnerabilities.count = 0`, `vulnerabilities.found = false`, and an empty vulnerability list; warnings are empty. This is a clean RustSec advisory result for this exact lockfile against the recorded advisory database revision, not a general security approval or substitute for source review, licence review, or compatibility testing.
- SHA-256: candidate Cargo.toml `9470f2e445627e7a3a84e8652d69845b27fc414687183c77aad53badec05d567`.
- SHA-256: candidate Cargo.lock `611005c86b1b628df302c93d13abc65c57bfda55ff18e0dfc21c79a86ee303b9`.
- SHA-256: cargo-audit text log `46316c9293a1cf96f799d47ecdb3b418a595d9443c15637a4f7cf334c13b22bc`.
- SHA-256: cargo-audit JSON report `c86ce36bd4b8cee762322805ccdece075f50435756c8ff96b3899e3e69821a0f`.

### Build prerequisite and remaining blocker

- A fresh read-only privilege check confirmed `sudo -n true` is unavailable, `libssl-dev` remains uninstalled, and `cargo-audit` was absent before the user-level installation.
- APT simulation for the exact candidate `libssl-dev=3.0.13-0ubuntu3.18` showed one new package, zero upgrades, and zero removals. No package was installed because an interactive privilege prompt is required and no such authorization was given. Do not bypass the prompt or install it without the user's explicit approval through the host confirmation flow.
- The isolated candidate build remains BLOCKED at `openssl-sys` because OpenSSL development headers and `openssl.pc` are unavailable. This is not evidence of a Rust source compilation defect. The prior parser finding remains independently blocking: duplicate unknown top-level client-data keys are accepted by the candidate parser.
- B0 remains **PARTIAL / BLOCKED**. The RustSec scan is now VERIFIED clean for the exact candidate lockfile and recorded advisory DB revision, but the candidate has not passed a complete build, reproducible Rust 1.88 build, strict duplicate-key validation, Debian 13/browser matrix, or actual browser/UHID/UP/UV interoperability testing. No dependency is selected or approved.

### Scope and disposition

- This is a documentation-only checkpoint. No Guardian source, tests, dependencies, lockfiles, system packages, kernel modules, device permissions, services, credentials, GitHub permissions, rulesets, or branch protection were changed.
- PR #45 remains **DRAFT** and unmerged. No SyntraKey or Slice B implementation, prototype, package, or production integration is authorized by this checkpoint.


## Incremental checkpoint — 2026-12-14: OpenSSL prerequisite and WebAuthn candidate build

### Approved system prerequisite — VERIFIED

- The user explicitly approved the exact APT transaction through the Desktop Commander review panel and entered the administrator password locally. The command was `sudo apt-get install -y libssl-dev=3.0.13-0ubuntu3.18`.
- APT installed exactly one new package: `libssl-dev:amd64 3.0.13-0ubuntu3.18`; zero upgrades, zero removals, 29 packages left not upgraded. Download size 2,410 kB; reported additional disk use 13.3 MB.
- The command completed with exit code 0. Independent verification: `dpkg-query` reports `install ok installed 3.0.13-0ubuntu3.18`; `pkg-config --modversion openssl` reports `3.0.13`; `/usr/include/openssl/ssl.h` exists.
- This checkpoint supersedes the earlier historical statement that libssl-dev was absent. No other package, service, kernel module, device permission, or system configuration was changed by this installation.
- Installation evidence: `~/.syntra-guardian/b0-preflight-20261214/libssl-dev-install-20261214.log`; SHA-256 `334b5a6221fbdcda4dbf7e029f2779d6168fb6e72a9e4cfef4da9c6d59774c72`.

### Isolated WebAuthn candidate build — VERIFIED on local stable toolchain

- Re-ran the isolated evaluation project at `~/.syntra-guardian/b0-preflight-20261214/webauthn-rs-0.5.5-resolution` with `CARGO_BUILD_JOBS=2 cargo check --locked`.
- Build completed successfully with exit code 0; Cargo reported `Finished dev profile` in 3m 08s. The build compiled/check-compiled `webauthn-rs 0.5.5`, `webauthn-rs-core 0.5.5`, `webauthn-rs-proto 0.5.5`, OpenSSL bindings, and the evaluation crate. No compiler warnings or errors appeared in the captured log.
- Toolchain used: Rust/Cargo `1.99.1`. This proves the isolated candidate builds on the current local stable toolchain only. It does **not** prove a Rust 1.88 build of this separate candidate; Guardian's hosted Rust 1.88 workflow tests only the Guardian PR tree, not this isolated evaluation project.
- Candidate manifest SHA-256 remains `9470f2e445627e7a3a84e8652d69845b27fc414687183c77aad53badec05d567`; lockfile SHA-256 remains `611005c86b1b628df302c93d13abc65c57bfda55ff18e0dfc21c79a86ee303b9`. No candidate manifest or lockfile was changed.
- Build log: `~/.syntra-guardian/b0-preflight-20261214/webauthn-rs-0.5.5-cargo-check-after-openssl.log`; SHA-256 `f1cdc8e6c7725d47b68cd6dbb3477a4a1ac2aa4ce40a23b9bd7096b133fc7018` (103 lines).

### Exact-head hosted checks — VERIFIED

- PR #45 exact head at this checkpoint: `b636494f936df61dd5767036dab93910bc764a8f`; base remains `1d8d80781265ff60ee3be35f101aba4a10951646`.
- Guardian CI run #383 (ID `49428334419`): stable format/check/test/Clippy **success**; Rust 1.88 MSRV check/test **success**.
- CodeQL run #105 (ID `49428334329`): CodeQL Actions **success** and CodeQL Rust **success**.
- These results apply to the exact documentation-only PR #45 head, not the isolated candidate build.

### Remaining B0 blockers and disposition

- The duplicate-unknown-top-level-field acceptance finding in `webauthn-rs-proto 0.5.5` remains unresolved and independently blocks adoption. The prior exact parser probe still stands; no parser mitigation or implementation was added.
- A reproducible Rust 1.88 build of the isolated candidate, Debian 13 compatibility, browser-to-UHID interoperability, actual authenticator registration/authentication, and UP/UV enforcement tests remain outstanding.
- The RustSec result remains clean for the exact candidate lockfile and recorded advisory database revision only; it is not a general security approval.
- B0 remains **PARTIAL / BLOCKED**. No dependency is selected or approved. No parser implementation, SyntraKey prototype, or Slice B implementation is authorized.
- PR #45 remains **OPEN / DRAFT / UNMERGED**. This checkpoint is documentation-only; no Guardian source, tests, dependencies, lockfiles, CI configuration, GitHub permissions, branch protection, or runtime behavior changed.


## Incremental checkpoint — 2026-12-14: isolated strict JSON duplicate-key validator prototype

### Prototype scope and location

- Implemented only in the private local evaluation directory `~/.syntra-guardian/b0-preflight-20261214/strict-json-validator/`; it is not in the Guardian Git repository and is not wired into Guardian or WebAuthn runtime.
- User explicitly authorized an isolated prototype and adversarial testing. No production implementation, dependency adoption, or integration was authorized.
- The prototype uses a streaming `serde_json::Deserializer` custom `Visitor` / `MapAccess`; it does not first materialize an object/map. It decodes keys through serde_json and keeps a per-object `HashSet<String>`, rejecting duplicates before the candidate RP parser is called.
- The API validates the original byte slice without modifying it. A future integration must validate and then pass that exact same immutable byte slice to the WebAuthn parser to preserve raw clientDataJSON bytes.
- Requires an object root and end-of-input; error messages do not echo input content. It uses decoded JSON string equality and deliberately does not perform Unicode normalization.

### Explicit bounds

- Maximum input: 65,536 bytes.
- Maximum nested value depth: 32 (root object depth 0).
- Maximum JSON values: 8,192, including root.
- Maximum decoded object-key size: 1,024 UTF-8 bytes.
- Aggregate input bound limits total key/string storage; per-object sets are dropped after each object is traversed.

### Adversarial regression results — VERIFIED

- **29 tests passed, 0 failed**, including recognized/unknown duplicate keys, nested objects, objects inside arrays, sibling object scope, ASCII escapes, surrogate-pair Unicode, escaped slash/quote/backslash/control keys, malformed/trailing input, non-object roots, exact and over-limit byte/key/depth/value budgets, multibyte key byte lengths, and non-disclosure of submitted content in errors.
- Most important integration regression: `serde_json::from_slice::<webauthn_rs_proto::CollectedClientData>` accepts a duplicate unknown top-level key in the same test fixture that the strict guard rejects with `duplicate JSON object key`. A unique client-data fixture passes the guard and deserializes successfully.
- The regression test demonstrates a viable pre-validation strategy for this specific parser behavior. It does not prove complete WebAuthn security or production suitability.

### Local quality and dependency checks — VERIFIED

- Rust/Cargo used: `1.99.1`. Installed toolchains are stable 1.99.1 and 1.85.0; Rust 1.88 is not installed.
- `cargo fmt -- --check`: passed.
- `CARGO_BUILD_JOBS=2 cargo clippy --locked --offline --all-targets -- -D warnings`: passed.
- `CARGO_BUILD_JOBS=2 cargo test --locked --offline`: passed, 29/29.
- `CARGO_BUILD_JOBS=2 cargo check --locked --offline`: passed.
- `cargo audit --no-fetch`: exit 0; 45 crate dependencies scanned; zero vulnerabilities, no warnings or informational advisories in the JSON report. RustSec database revision `7cd1422bbafa6933e799b7fe817d744cbf946ead` (1,645 advisories; database worktree clean).
- This audit result is limited to the prototype's exact lockfile and recorded advisory database revision.

### Evidence hashes

- `Cargo.toml`: `cb8bcc8469aa6c0cae571754d2977cd4a232c6d2b59980cbbe8c17d4a1bd7fc4`.
- `Cargo.lock`: `6d8e0418ccf17d04dadc7b6cab74fa5e54a6d2e11a824e24e0ff53741e07cbba`.
- `src/lib.rs`: `9036bf3aaca0ad8be2aa69653a8fffc1f9028fcecd2127ccc08f78bcba6b2329`.
- `README.md`: `cffa93e4ff3c353d67fc8715a069a9db3391412212132a892ef2c681db8cf190`.
- Final verification log: `beac6ed4d26da4b43baa62cdbd4c6f7420b86ea4daf0f385e9e567e92cc3bcda`.
- RustSec JSON report: `499ac3e80e032f05d648f144f7f1f7a311c7628d2a9cc65630e5272f1818c488`.
- Full local checkpoint transcript: `~/.syntra-guardian/b0-preflight-20261214/strict-json-validator-checkpoint.log`.

### Remaining limitations / disposition

- Rust 1.88 compilation of the prototype remains unverified; no toolchain was installed.
- No fuzzing campaign, Miri, formal review, performance benchmark, browser/UHID integration, real WebAuthn ceremony, or UP/UV verification has been performed.
- No Guardian source, tests, dependencies, lockfiles, runtime behavior, GitHub settings, permissions, or branch protections changed.
- B0 remains **PARTIAL / BLOCKED** pending independent review, Rust 1.88 and target-platform validation, and end-to-end security tests. The candidate dependency remains unselected and unapproved.
- PR #45 remains documentation-only, **OPEN / DRAFT / UNMERGED**. This checkpoint does not authorize production integration, dependency adoption, or merge.


## Incremental checkpoint — 2026-12-14: deterministic mutation campaign and candidate build

### Strict JSON guard adversarial campaign — VERIFIED

- Added standalone private harness `src/bin/campaign.rs`; no production/Guardian code.
- Fixed PRNG seed: `0x5eedcafed00df00d`.
- 100,000 cases: 10,000 grammar-generated valid JSON; 30,000 injected root/nested/array-contained duplicate-key cases; 50,000 seeded byte mutations; 10,000 arbitrary binary inputs.
- Six resource-boundary checks cover exact/over input size, exact/over depth, overlong decoded key, and over-budget values. Invalid UTF-8 is included as a seed.
- Each mutated/arbitrary input is checked for panic via `catch_unwind`; accepted inputs must also parse as JSON with object roots. All injected duplicate cases must reject.
- Result: **100,000 cases**; all 10,000 generated valid documents accepted; all 30,000 injected duplicate-key documents rejected; zero panics across 60,000 mutation/arbitrary-byte cases; accepted mutations also parsed as JSON objects; all six resource checks passed. Runtime approximately 2.4 seconds.
- This is deterministic mutation-based fuzzing, not coverage-guided fuzzing. No libFuzzer/`cargo-fuzz`, AFL, coverage instrumentation, corpus minimization, or sanitizer campaign has been performed.

### Final validator quality gate — VERIFIED

- `cargo fmt -- --check`: pass.
- `cargo clippy --locked --offline --all-targets -- -D warnings`: pass.
- `cargo test --locked --offline`: 29 passed, 0 failed.
- `cargo check --locked --offline`: pass.
- Mutation campaign: pass, 100,000 cases.
- `cargo audit --no-fetch --json`: valid JSON; 45 crate dependencies scanned; zero vulnerabilities; no warnings/informational advisories.
- Evidence is preserved in `~/.syntra-guardian/b0-preflight-20261214/`; full source/evidence hashes are recorded in `strict-json-validator-checkpoint.log`.

### OpenSSL prerequisite and candidate build — VERIFIED

- Previously approved package is installed: `libssl-dev 3.0.13-0ubuntu3.18`. `dpkg-query` confirms installed status; `pkg-config` reports OpenSSL 3.0.13.
- APT history records the exact install command and one package added only, with no upgrades/removals in that transaction.
- Isolated candidate `webauthn-rs = 0.5.5` now passes `CARGO_BUILD_JOBS=2 cargo check --locked`.
- `CARGO_BUILD_JOBS=2 cargo test --locked` compiled the full candidate graph, including `webauthn-rs-proto`, `webauthn-rs-core`, and `webauthn-rs` 0.5.5. It reports zero project tests; no tests are defined in that isolated package.
- `CARGO_BUILD_JOBS=2 cargo clippy --locked --all-targets -- -D warnings`: pass.
- Candidate lockfile remains unchanged (SHA-256 `611005c86b1b628df302c93d13abc65c57bfda55ff18e0dfc21c79a86ee303b9`). Candidate build used local Rust 1.99.1; Rust 1.88 is not installed and MSRV compatibility remains unverified.

### Remaining limitations / disposition

- No coverage-guided fuzzing, Miri, sanitizers, performance benchmark, independent review, browser/UHID integration, actual WebAuthn ceremony, or UP/UV verification.
- No Debian 13 target matrix; local host is Linux Mint 22.3.
- Guard remains isolated and unintegrated. No Guardian source/tests/dependencies/lockfiles/runtime changed.
- B0 remains **PARTIAL / BLOCKED**. Candidate dependency remains unselected and unapproved. No production integration or merge is authorized.


## Incremental checkpoint — 2026-12-15: coverage-guided fuzzing — VERIFIED

### Isolated harness

- Separate fuzz workspace: `~/.syntra-guardian/b0-preflight-20261214/strict-json-fuzz/`, importing the already-isolated validator by local path. No code or dependencies added to Guardian or the production runtime.
- User-local tools: `cargo-fuzz 0.13.2`; Rust `1.102.0-nightly (995a63205, 2026-12-14)`, minimal profile. Stable remains default at Rust 1.99.1.
- Target passes arbitrary bytes to the validator. If accepted, it independently parses the same bytes and asserts a JSON object root. AddressSanitizer enabled. Seed corpus covers normal client data, duplicate recognized/unknown/escaped/nested keys, invalid UTF-8, trailing data and excessive nesting; 15-token dictionary.

### Bounded coverage-guided run — VERIFIED

- Actual runtime approximately 126 seconds (120-second configured budget plus worker shutdown overhead).
- **2,031,612 executions**, **1,146 instrumented coverage counters**, **3,744 feature edges**.
- Final reported corpus 1,045 entries; retained on-disk corpus 1,060 files (including 10 initial seeds), approximately 4.3 MiB.
- **Zero crashes, zero timeouts, zero OOM events, zero crash artifacts.**
- Two workers; maximum input 65,537 bytes; 5-second per-input timeout; 1 GiB RSS limit.
- Coverage counters are not a source-line coverage percentage. This bounded initial run is not exhaustive verification or a security guarantee.

Reproduction command (from the fuzz workspace):

```sh
cargo +nightly fuzz run --fuzz-dir fuzz -j 2 --sanitizer address \
  validate_client_data_json fuzz/corpus/validate_client_data_json -- \
  -max_total_time=120 -timeout=5 -rss_limit_mb=1024 -max_len=65537 \
  -dict=fuzz/dictionaries/client_data.dict -print_final_stats=1
```

### Post-fuzz verification — VERIFIED

- Validator fmt, Clippy (`-D warnings`), offline check: pass.
- Validator tests: **29 passed, 0 failed**.
- Root and fuzz target formatting: pass.
- Isolated fuzz lockfile audit: **57 dependencies, zero vulnerabilities, zero warnings/informational advisories**.
- RustSec database revision: `7cd1422bbafa6933e799b7fe817d744cbf946ead` (1,645 advisories loaded).

### Evidence and boundaries

- Fuzz source, manifest, dictionary, lockfile, README, corpus and run logs are preserved in the private evaluation directory. SHA-256 hashes and the exact run output are recorded in `strict-json-validator-checkpoint.log`.
- No Guardian source/tests/dependencies/lockfiles/workflows/settings/permissions/runtime changed. Main checkout and untracked G3 evidence remain untouched.
- B0 remains **PARTIAL / BLOCKED**. Remaining gates include longer fuzzing, Miri, independent review, Rust 1.88 validation of the candidate, Debian 13/browser/UHID integration, real WebAuthn ceremony and UP/UV verification.
- No dependency selection, production integration, or merge is authorized.


## Incremental checkpoint — 2026-12-15: Miri and extended validator fuzzing — VERIFIED

### Isolated validator Miri run

- Installed Miri and rust-src components for the existing user-local Rust 1.102.0-nightly toolchain. Stable remains the default.
- Exact command in the private validator workspace: `CARGO_BUILD_JOBS=2 cargo +nightly miri test --locked --offline`.
- Result: **29 passed, 0 failed**; binary and doc-test targets contained zero tests; Miri test execution took 55 seconds; process exit code 0.
- No Miri-detected undefined-behavior or interpreter error occurred in this test suite. This is not a formal proof and does not cover untested paths.

### Extended AddressSanitizer-backed libFuzzer campaign

- Reused the retained corpus and dictionary; no harness/source/dependency changes.
- Configured 300 seconds; libFuzzer reported **303 seconds**, exit code 0.
- Executions: **4,270,786**.
- Final instrumented coverage counters: **1,258**; feature edges: **4,423**.
- Final libFuzzer corpus: 1,024 entries; retained on-disk corpus: 1,258 files.
- Crashes: **0**; timeouts: **0**; OOM events: **0**; crash artifacts: **0**.
- Two workers; max input 65,537 bytes; per-input timeout 5 seconds; 1 GiB RSS limit.
- This is a bounded campaign, not exhaustive verification. Coverage counters are not source-line coverage percentages and do not prove absence of vulnerabilities.
- Exact run transcript SHA-256: `854761f53ded9734cdbac3fe41ca042ea72185f50863aa90be45d1703b76d81b`.

### Post-campaign verification

- Validator formatting: **PASS**.
- Validator Clippy with warnings denied: **PASS**.
- Validator offline tests: **29 passed, 0 failed**.
- Validator offline check: **PASS**.
- Fuzz workspace formatting with stable rustfmt: **PASS**.
- Exact fuzz lockfile audit: **57 dependencies, zero vulnerabilities, zero warnings, zero informational advisories**; 1,645 advisories loaded.
- Fuzz lockfile SHA-256 unchanged: `069ba5d5d0a506b2f6bb33a61c38632e50a7172a0ba857c6c7eef45e1101f27a`.
- Audit JSON SHA-256: `a71dd04dd52b35bf9954bdad3fa24583d776a21aa7e5def718e8a1c5617a476c`.
- Post-campaign verification log SHA-256: `f969b1d0fc096c8bff7fb2803f60a38fea78e7e72668dac26dde087f9801c289`.

### Candidate build prerequisite and limits

- `libssl-dev 3.0.13-0ubuntu3.18` is installed; OpenSSL pkg-config reports 3.0.13.
- Isolated `webauthn-rs 0.5.5` candidate project passes `CARGO_BUILD_JOBS=2 cargo +stable check --locked --offline` on local Rust 1.99.1.
- This does **not** verify the isolated candidate under Rust 1.88. The hosted Rust 1.88 job verifies Guardian's repository baseline, not this separate private candidate project.
- No candidate dependency selection or production adoption is approved.

### Scope and disposition

- Private evaluation source, corpus, logs, audit reports and Miri build artifacts remain outside the Guardian repository.
- This PR remains documentation-only. No Guardian source, tests, dependencies, lockfiles, workflow, runtime, GitHub permissions, or branch protection changed.
- B0 remains **PARTIAL / BLOCKED** pending independent review, Rust 1.88 candidate validation, Debian 13/browser/UHID/real-ceremony and UP/UV gates.
- PR #45 remains **OPEN / DRAFT / UNMERGED**. No production integration, dependency adoption, or merge is authorized.
- Previous exact head `bc74c848563fa2b9baa8fa10b6cbded731f959a0` completed Guardian CI (stable format/check/test/Clippy and Rust 1.88 MSRV) and CodeQL Rust/Actions successfully. This documentation follow-up will require fresh exact-head hosted checks; do not reuse prior-head results as verification of the new commit.


## Incremental checkpoint — 2026-12-15: duplicate-key fuzz oracle strengthened — VERIFIED

### Review finding and harness correction

- A source review found the earlier fuzz adapter only asserted that validator-accepted inputs were valid JSON objects. It did not independently assert the duplicate-key rejection invariant. The validator's deterministic tests did cover duplicate keys, but the fuzz adapter needed this additional property.
- The private adapter now uses a separate recursive reference visitor with its own per-object decoded-key sets. It uses the same serde_json parser library but independent visitor/key-tracking code.
- For every parseable object, the reference visitor detects duplicate decoded keys at root and nested object levels, including objects inside arrays and escaped-equivalent key spellings.
- The fuzz property asserts that any parseable object containing duplicate decoded keys must be rejected by the validator. Any validator-accepted input must parse as a duplicate-free JSON object with no trailing data.
- This is not an independent JSON parser. Shared serde_json parser defects are outside the reference visitor's coverage.
- Four adapter unit tests cover root/nested/escaped duplicates, sibling-object key scope, and accepted/rejected examples.

### Adapter verification

- Adapter unit tests: **4 passed, 0 failed**.
- Adapter Clippy with warnings denied: **PASS**.
- Adapter/fuzz package locked offline check and formatting: **PASS**.
- Miri on the adapter/reference visitor: **4 passed, 0 failed**, exit 0; 0.94-second test execution.
- Miri log SHA-256: `e1e83ff25a79b293b4eb83234ccd8ca5233545cc8b537777abf2d3112d34a71f`.
- Root workspace audit: 46 dependencies, zero vulnerabilities, zero warnings, zero informational advisories.
- Exact fuzz lockfile audit: 57 dependencies, zero vulnerabilities, zero warnings, zero informational advisories.
- Root audit JSON SHA-256: `7ab66b4a66f47eed3851307522141fbc67af8de8c0ba824ba41bc99edd347d2b`.
- Fuzz audit JSON SHA-256: `a71dd04dd52b35bf9954bdad3fa24583d776a21aa7e5def718e8a1c5617a476c`.
- Adapter source SHA-256: `b99531816b0baa8c3a6931cbb3c725df0cf6064996e1b7a1f0d40e8b5891ac27`.
- Adapter manifest SHA-256: `bc03e2b58d6debfdf41ca134ea95103fd8e95645497a4b81cc6d414e6d010247`.
- Root lockfile SHA-256: `3cccd7a70aa625d7f2fb747275ff6f29de14e05ef1c67ed9f8876c3e99cd31f3`.
- Fuzz lockfile SHA-256: `897fc92db95d212bd68f707a6ba45b96a7bfdb5fd3b1ffad291a620d8db306bb`.

### AddressSanitizer-backed campaign with duplicate-key oracle

- Configured 300 seconds; libFuzzer reported **300 seconds**, exit code 0.
- Executions: **3,132,746**.
- Final instrumented coverage counters: **1,460**; feature edges: **5,766**.
- Final libFuzzer corpus: 1,085 entries; retained on-disk corpus: **1,529 files**.
- Crashes: **0**; timeouts: **0**; OOM events: **0**; crash artifacts: **0**.
- Two workers; max input 65,537 bytes; per-input timeout 5 seconds; 1 GiB RSS limit.
- Run log SHA-256: `3e96f066e9371e29eb6b84b4a1d3dfdecc789210202e61a55ddbac6f496ffc20`.
- Post-fuzz verification log SHA-256: `d182a9efe1bc071aabbc973da8ded667ea313c15f632d63027637b4c4e36994f`.
- This is bounded fuzz evidence, not exhaustive verification. The reference visitor shares serde_json's parser and is not an independent parser implementation.

### Scope and disposition

- All harness/source/corpus/log/audit changes are private and outside the Guardian repository.
- No Guardian source, tests, dependencies, lockfiles, workflows, settings, permissions, runtime or main checkout changed.
- The validator remains an isolated evaluation prototype; no production integration or dependency selection is authorized.
- B0 remains **PARTIAL / BLOCKED** pending independent review, Rust 1.88 candidate validation, Debian 13/browser/UHID/real-ceremony and UP/UV gates.
- The immediately preceding documentation commit `5f9432365482d62ce0b5e903f713c5b2ccb73b59` passed all four hosted checks: Guardian format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Actions and CodeQL Rust. This follow-up requires fresh exact-head hosted checks.
- PR #45 remains **OPEN / DRAFT / UNMERGED**. No dependency adoption, production integration or merge is authorized.


## Incremental checkpoint — 2026-12-15: isolated WebAuthn candidate Rust 1.88 validation — VERIFIED (dependency graph only)

### User-authorized toolchain installation — VERIFIED

- User explicitly authorized a separate user-local Rust 1.88.0 toolchain. Installed with `rustup toolchain install 1.88.0 --profile minimal --component rustfmt --component clippy`.
- Exact compiler: `rustc 1.88.0 (6b00bc388 2025-06-23)`; Cargo 1.88.0; rustfmt 1.8.0; Clippy 0.1.88.
- Existing stable 1.99.1, nightly 1.102.0-nightly, and 1.85.0 remain installed. Default remains stable 1.99.1; no default override, sudo, or system configuration change was made by this toolchain installation.
- The previously approved `libssl-dev 3.0.13-0ubuntu3.18` prerequisite is now verified installed; pkg-config reports OpenSSL 3.0.13. Previously pending PID 416571 is no longer running.

### Exact candidate Rust 1.88 checks — VERIFIED

- Isolated project: `~/.syntra-guardian/b0-preflight-20261214/webauthn-rs-0.5.5-resolution`.
- Manifest pins `webauthn-rs = "=0.5.5"`, enables its default feature set (including `attestation`), and declares Rust 1.88.
- `CARGO_BUILD_JOBS=2 cargo +1.88.0 check --locked --offline`: **PASS**, full dependency graph compiled, including `webauthn-rs`, `webauthn-rs-core`, `webauthn-rs-proto`, OpenSSL and `openssl-sys`.
- `CARGO_BUILD_JOBS=2 cargo +1.88.0 check --locked --offline --all-targets`: **PASS**.
- `CARGO_BUILD_JOBS=2 cargo +1.88.0 test --locked --offline`: command **PASS**, but reports **0 tests**. The evaluation project's entry point is only `fn main() {}`; there are no application, API, or behavior tests. Do not interpret this as authenticator integration test coverage.
- `CARGO_BUILD_JOBS=2 cargo +1.88.0 clippy --locked --offline --all-targets -- -D warnings`: **PASS**, with the same limitation: the evaluation binary is empty and no application integration is linted.
- `cargo +1.88.0 fmt --all -- --check`: **PASS**.
- `cargo +1.88.0 metadata --locked --offline --format-version 1 --no-deps`: **PASS**.
- All commands used `--locked --offline`; no lockfile update or dependency fetch was permitted.
- Manifest SHA-256 remains `9470f2e445627e7a3a84e8652d69845b27fc414687183c77aad53badec05d567`; lockfile SHA-256 remains `611005c86b1b628df302c93d13abc65c57bfda55ff18e0dfc21c79a86ee303b9`, both matching the pre-install baseline.
- Verification log SHA-256: `855c427023ba8dc7dc1c0c71249f253ea5920db6f994331b709a1c46ee408958`.
- Toolchain/preflight log SHA-256: `2ff00632e0b3d1cc4a64ff3afc16dfad06539904f990e4c3b4a0653edf043171`.

### Exact candidate lockfile audit — VERIFIED

- `cargo audit --no-fetch --file Cargo.lock`: exit 0; 118 dependencies; zero vulnerabilities, warnings, and informational advisories.
- RustSec advisory DB revision: `7cd1422bbafa6933e799b7fe817d744cbf946ead` (1,645 advisories loaded).
- Audit JSON SHA-256: `c86ce36bd4b8cee762322805ccdece075f50435756c8ff96b3899e3e69821a0f`.
- This is a result for this exact lockfile and DB revision, not a general security or licence approval.

### Scope, interpretation and remaining gates

- **VERIFIED:** the pinned `webauthn-rs 0.5.5` dependency graph compiles under Rust 1.88.0 on Linux Mint 22.3 x86_64 with default attestation feature enabled.
- **NOT VERIFIED:** application/API integration, browser-to-UHID interoperability, Debian 13 target behavior, real authenticator registration/authentication, UP/UV enforcement, or production readiness.
- The duplicate-unknown-top-level-client-data-key parser finding remains unresolved. The isolated strict JSON validator is not integrated.
- No Guardian source, tests, dependencies, lockfiles, workflows, runtime configuration, GitHub settings, permissions, or branch protections changed. Main checkout and untracked G3 evidence remain untouched.
- No dependency selection, production integration, release, or merge is authorized. PR #45 remains **OPEN / DRAFT / UNMERGED**.
- B0 remains **PARTIAL / BLOCKED** pending independent security review, parser mitigation/integration design, Debian 13/browser/UHID/real-ceremony testing, and UP/UV validation.
- Previous exact PR #45 head `72e3eb44ad532f30e4fcd154ad39f44092d4d208` passed all four hosted checks. This documentation-only follow-up requires fresh exact-head CI and CodeQL checks.

## Latest checkpoint — 2026-12-15: Rust 1.88 strict JSON parser-gate evaluation

- The separate local strict-JSON validator evaluation now includes `tests/webauthn_parser_gate.rs`; it remains outside the Guardian repository and is not wired into Guardian or production WebAuthn runtime.
- The valid-input integration test validates first, then deserializes the exact same immutable byte slice into `webauthn_rs_proto::CollectedClientData`. It verifies the input pointer, length, and byte contents are unchanged; no re-encoding or normalization occurs.
- The duplicate-unknown-key integration test confirms `webauthn-rs-proto 0.5.5` accepts the duplicate when called directly, while the guard rejects it before the parser is invoked.
- Exact Rust/Cargo 1.88.0 local verification, all commands `--locked --offline`: format check **PASS**; validator unit tests **29/29 PASS**; parser-gate integration tests **2/2 PASS**; all-targets `cargo check` **PASS**; all-targets Clippy with `-D warnings` **PASS**.
- Evaluation `Cargo.toml` and `Cargo.lock` SHA-256 hashes are unchanged: `cb8bcc8469aa6c0cae571754d2977cd4a232c6d2b59980cbbe8c17d4a1bd7fc4` and `6d8e0418ccf17d04dadc7b6cab74fa5e54a6d2e11a824e24e0ff53741e07cbba`.
- Final local verification log: `~/.syntra-guardian/b0-preflight-20261214/webauthn-parser-gate-rust-1.88-final-verification.log`; SHA-256 `7a4bba7b5ea6aa0d9ef96dbfd4b6119c40877fef4fc071f0b319228e899e0275`.
- These results validate only the isolated parser-gate call sequence and its Rust 1.88 compatibility. They do not establish browser-to-UHID behavior, a real authenticator ceremony, UP/UV semantics, Debian 13 behavior, independent security approval, or production readiness.
- No Guardian source, tests, dependency declarations, lockfiles, CI, or runtime behavior changed. No dependency selection, production integration, release, or merge is authorized. PR #45 remains **OPEN / DRAFT / UNMERGED**.

## Latest checkpoint — 2026-12-16: hosted CI complete; Miri parser-gate evaluation

- Exact PR #45 head `29a9acf8b2ba98d51cd37bd10863ba61e9514dd8` completed all four hosted jobs successfully: Guardian stable CI (format/check/test/Clippy), Guardian Rust 1.88 MSRV (check/test), CodeQL Rust, and CodeQL Actions. Workflow runs: Guardian CI `49685282049`; CodeQL `49685281975`.
- The isolated strict-JSON evaluation's two parser-gate integration tests passed under Miri 1.102.0-nightly default mode: 2 passed, 0 failed. They cover duplicate unknown-key rejection before WebAuthn deserialization and the valid-data same-immutable-slice parser path.
- Miri scope is deliberately reported as **PARTIAL**. A full 29-test Miri run was not completed: the first run's optional symbolic-alignment mode flagged a `memchr` SSE2 alignment path through `serde_json` and explicitly warned of possible false positives; the normal-mode full run passed the earlier tests but was stopped after 194.88 seconds in `rejects_value_count_over_budget` to bound compute. Do not interpret this as a full Miri pass. The resource-stress test remains covered by native tests and the bounded fuzz campaign.
- Miri targeted log: `~/.syntra-guardian/b0-preflight-20261214/strict-json-miri-parser-gate-tests.log`, SHA-256 `314d31272ebd380c3364ee0d77936106f03887c63823f634e90b2539c6914b35`.
- The isolated evaluation manifest/lockfile/source/test hashes are unchanged. No Guardian production code, dependencies, or runtime behavior changed. PR #45 remains **OPEN / DRAFT / UNMERGED**.


## Latest checkpoint — 2026-12-16: exact-head hosted verification and required UP/UV acceptance matrix

- Exact PR #45 head `dda790aefcbbca01a3f4900de37b1cef6da1ee52`: Guardian CI run `49686680291` completed both jobs successfully (stable format/check/test/Clippy; Rust 1.88 MSRV check/test). CodeQL run `49686680038` completed both jobs successfully (CodeQL Rust; CodeQL Actions). All four jobs are **PASS** for this exact head.
- Added `docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md`, a design-only security acceptance contract. It defines mandatory UP+UV checks at registration and every assertion, required RP and verifier policy, no grandfathering for credentials enrolled without verified UV, fail-closed library/configuration behavior, SyntraKey UP/UV conformance, physical-key control testing, exact browser/platform evidence, and negative cases.
- Added a cross-reference to §19 of `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`. These are documentation-only changes; no Rust source, tests, dependencies, lockfiles, features, runtime, OS permissions, UHID configuration, or GitHub settings changed.
- The matrix is a proposed acceptance contract, not proof of enforcement. The source-level observation remains: `webauthn-rs 0.5.5` security-key convenience helpers request UV **Preferred**, while the generic passkey authentication helper requests **Required**. No API path or dependency is selected.
- **VERIFIED:** exact-head hosted checks all green; matrix and plan cross-reference authored.
- **UNVERIFIED / BLOCKED:** matrix review/approval, independent security review, safe adapter enforcement, physical-key interactive ceremonies, Debian 13 browser matrix, SyntraKey UHID/CTAP2 interoperability, and real UP/UV ceremonies.
- PR #45 remains **OPEN / DRAFT / UNMERGED**. No implementation, dependency adoption, release, or merge is authorized. Main checkout and six untracked G3 evidence directories remain untouched.


### UP/UV matrix precision correction — attestation:none

- A standards cross-check against W3C WebAuthn Level 4 §5.4.7, §7.1 and §8.7 identified an important wording distinction: the parent plan sets registration attestation conveyance to `none`; the None attestation statement is empty and supplies no authenticator attestation signature or trust path.
- The matrix now distinguishes registration from assertion. Registration still checks the returned attestation object's UP/UV flags because the RP requires UV, but those flags are not cryptographically attested under `attestation: none`. Every approval-time assertion must carry UP=1 and UV=1 in authenticator data covered by a verified assertion signature.
- No hardware/model/provenance assurance is inferred from registration flags. The physical-key and SyntraKey real-ceremony gates remain unverified.
- Updated the matrix and implementation-plan §19 cross-reference before treating the design as stable. Sources are linked in the matrix.


- Follow-up wording precision: credential state records the registration request as Required and the observed UV=1 registration flag, explicitly labeled as browser-delivered under `attestation: none`, not as cryptographic authenticator attestation. Legacy records lacking that request/observation are not grandfathered.


## Incremental checkpoint — WebAuthn UP/UV standards precision review

- PR #45 branch `architecture/syntrakey-foundation-b0-amendment` was rechecked before editing: exact remote head `679e33727fdc2e894a5a8042702a4260e8be82f1`; base branch `architecture/phase-b-slice-b-implementation-plan` exact SHA `1d8d80781265ff60ee3be35f101aba4a10951646`. PR #45 remains **OPEN / DRAFT / UNMERGED**.
- Read-only standards cross-check confirmed WebAuthn Level 3 is the W3C Recommendation dated 25 August 2026; WebAuthn Level 4 is a First Public Working Draft dated 15 September 2026. The matrix now cites Level 3 as its normative baseline and identifies Level 4 as draft-only supplemental material.
- Corrected the distinct API option locations: registration uses `authenticatorSelection.userVerification = "required"`; assertion uses `PublicKeyCredentialRequestOptions.userVerification = "required"`.
- Made the project's registration UP policy explicit: this approval-enrollment flow must not use conditional mediation; it requires UP=1 and UV=1 at registration. The W3C Level 3 reference now states its conditional-mediation exception accurately.
- This is a documentation precision review, not an independent external security review. The outstanding independent security review remains **UNVERIFIED / BLOCKED**.
- Local PR worktree: `/tmp/syntra-guardian-pr45-rebased`; branch `review/pr45-rebased-checkpoint`; pre-change HEAD exactly matched the remote PR head. Only the UP/UV matrix and this append-only checkpoint record are intended to change.
- No Guardian Rust source, tests, dependency declarations, lockfiles, CI, runtime configuration, credentials, OS permissions, UHID configuration, GitHub settings, or main checkout changed. No dependency selection, production integration, release, or merge is authorized.
- Local `git diff --check` passed after the matrix edit. Fresh exact-head hosted checks are required after the documentation commit/push.

## Incremental checkpoint — safe passkey API source review and adapter test-oracle refinement

- Before this checkpoint, PR #45 exact head `3b42956a46835b5374f24e786b10ebb017012b87` completed all four required hosted jobs successfully: Guardian stable format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, and CodeQL Actions. Workflow runs: Guardian CI `49695469152`; CodeQL `49695469157`.
- A further read-only source review of the exact locally resolved `webauthn-rs 0.5.5` candidate identified a generic passkey API path that requests Required for both registration and assertion. The registration builder maps policy to `authenticatorSelection.userVerification`; the assertion builder maps it to `PublicKeyCredentialRequestOptions.userVerification`.
- The high-level assertion path rejects missing UP and missing UV under Required, verifies the signature, then constructs `AuthenticationResult`. Its public `user_verified()` getter is derived from the successfully verified authenticator data. This may let a future adapter explicitly enforce UV without exposing raw authenticator data to application code, subject to exact API tests and source pinning.
- The core library does not expose a public UP result getter; UP is enforced internally. A future adapter test must prove UP=0 returns `UserNotPresent`, UV=0 returns `UserNotVerified`, and neither produces a verified result or state transition.
- The library's credential-ID uniqueness check is commented out. Guardian must enforce global uniqueness in its host-owned credential store before activation.
- The security-key convenience helpers still use Preferred and remain unacceptable. The generic passkey path is only a candidate for further evaluation, not selected or approved.
- Updated the foundation assessment and UP/UV matrix to capture these source observations and sharpen the adapter test oracle. These changes remain documentation-only.
- This is an internal source review, not an independent external security review. Independent review, API-level tests, Debian 13/browser/physical-key/UHID ceremonies, and actual UP/UV enforcement remain **UNVERIFIED / BLOCKED**.
- No Guardian source, tests, dependencies, lockfiles, runtime, credentials, OS permissions, UHID configuration, GitHub settings, or main checkout changed. No dependency selection, production integration, release, or merge is authorized.


### Public checkpoint privacy correction

- Host-specific workstation names, absolute home-directory paths, and the remote desktop device identifier in earlier entries are redacted in this public copy.
- Repository refs, commit IDs, verification outcomes, and preservation decisions are retained; the private local audit record remains the source for host-specific operational evidence.
- This correction changes documentation only and does not alter the local checkout, evidence directories, credentials, or project runtime.


## Incremental checkpoint — 2026-12-19: PR #45 SyntraKey B0 assessment rebased onto verified PR #44

### Parent and rebase provenance

- PR #44 is fully verified and remains **OPEN / DRAFT** at head `7c6b2f3952645fc6412fb4c8697e5207d727f1b2`, based on PR #43 `060bd3502bb4a51c6c01b6376ee34d3a8fc9572d`. Exact-head Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy all **PASS**.
- PR #45 original remote head was `51c50936fe3684422331556879858cb6a5fe231c`, with old parent PR #44 head `7193531d9e457f547e4dfd33b656cdfd2fe0e353`. The remote branch was read before rebase; the original remote branch and earlier worktrees were preserved.
- Replayed all 29 PR-specific commits from the exact old parent `7193531...` onto verified PR #44 head `7c6b2f3...`. The rebase completed all 29 commits. Two content conflicts were resolved without dropping history: (1) the shared Slice B plan kept PR #44's refreshed 2026-12-19 Rust/MSRV/crate evidence while merging SyntraKey authenticator-role and reference material; (2) append-only checkpoint conflicts retained both current PR #44 and historical PR #45 entries.
- Rebased local head after the 29 original commits: `84ea0bd77bf649321bf8613fb2503787df6f2995`; exact merge base is PR #44 `7c6b2f3952645fc6412fb4c8697e5207d727f1b2`; 29 PR-specific commits are present.
- Unique PR #45 patch remains documentation-only across five files: `docs/B0_SECURITY_REVIEW_PACKAGE.md`, `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`, `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`, `docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md`, and this append-only checkpoint log.

### SyntraKey and B0 evidence state

- SyntraKey remains an optional, separate authenticator-side FIDO2/CTAP2 component. Guardian remains the WebAuthn relying party; the browser remains the WebAuthn client. SyntraKey does not own Guardian's RP challenge, document-digest binding, approval decision, or grants.
- The foundation assessment now points to the verified PR #44 head and refreshes its relying-party package observation to 2026-12-19. The exact published `webauthn-rs` 0.6.3 crate manifest declares Rust 1.89/MPL-2.0; the exact 0.5.5 manifest declares Rust 1.88/MPL-2.0. 0.6.3 is not compatible with the current Guardian Rust 1.88 MSRV. 0.5.5 remains B0 evaluation-only. Neither is selected or approved; no dependency, lockfile, or MSRV change is made.
- `soft-fido2` remains the closest functional UHID/CTAP2 ClientPIN reference but is AGPL-3.0 and not approved as a dependency. `passkey-rs` remains permissively licensed but its reviewed Linux implementation is HIDRAW client-side and does not supply the required UHID virtual-device/CTAP2 ClientPIN service path. No SyntraKey crate, source, service, package, key provider, or prototype is created.
- The Required UP/UV matrix remains a proposed security acceptance contract. Registration UP/UV flags under `attestation: none` are browser-delivered and not cryptographically attested; every approval-time assertion must still carry signed UP=1 and UV=1 after successful verification. No real assertion ceremony has established enforcement.
- **B0 remains PARTIAL / BLOCKED.** No independent third-party security review; no production parser integration; no API-level serialized Required-option regression tests; no interactive Debian 13 browser ceremony; no physical FIDO2 key control ceremony; no SyntraKey UHID/CTAP2/ClientPIN browser ceremony; no production credential lifecycle; and no BE/BS policy decision. The documented host evidence remains Linux Mint 22.3, not the first-release Debian 13 target. The headless localhost probe did not invoke registration/assertion or authenticator discovery.
- The isolated strict duplicate-key JSON guard and its Rust 1.88 native/Miri/fuzz results remain outside the Guardian repository. They are not integrated into Guardian and are not independent security assurance. The full Miri suite remained incomplete as documented. No existing B0 limitation is represented as closed by this rebase.
- `docs/B0_SECURITY_REVIEW_PACKAGE.md` now points to PR #44 exact base `7c6b2f3...`; its `As of: 2026-12-16` and evidence status are retained to avoid implying a new external review or a new ceremony.
- All older PR #45 chronological checkpoints remain appended as historical evidence. This checkpoint supersedes their prior parent/base/head pointers, not their dated test or host observations.

### Scope and validation

- No Guardian Rust source/tests, dependencies, Cargo manifests/lockfiles, workflows, runtime configuration, credentials, authenticator, device permissions, UHID kernel state, GitHub permissions/rulesets, production integration, or repository operations were changed.
- The PR #44 implementation plan remains documentation/design and does not authorize Slice B implementation. B0 remains read-only/assessment-only; SyntraKey prototype work and all production use require separate explicit approval.
- Markdown/link validation — **PASS**: 58 links scanned across the four substantive B0/design documents; all relative links resolve.
- Document structure — **PASS**: 1,138 lines and 46 level-two sections across the four substantive B0/design documents.
- `cargo fmt --all -- --check` — **PASS** (no Rust source files changed).
- `git diff --check` — **PASS**.
- No Rust `cargo check`/test/Clippy rerun is needed for this docs-only rebase; all source/test gates are inherited from exact verified parent PR #44 `7c6b2f3...`, and PR #45 adds no Rust source/tests.

### Remote handoff

- PR #45 remains local only at this checkpoint. Before pushing, verify its remote branch still points to exact old head `51c50936fe3684422331556879858cb6a5fe231c`; update with an explicit `--force-with-lease` against that SHA and read back both remote head and PR base.
- Keep PR #45 **OPEN / DRAFT / UNMERGED** and preserve B0's **PARTIAL / BLOCKED** status. Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license-policy checks must pass before considering any later action.


## Final checkpoint — 2026-12-19: PR #45 rebased, pushed, and exact-head verification complete

### Final remote identity

- PR #45 head: `5c5196a8cf355d1785f96a908d4c4da0d5824f71`.
- Parent PR #44 base: `7c6b2f3952645fc6412fb4c8697e5207d727f1b2`.
- The remote branch `architecture/syntrakey-foundation-b0-amendment` was read back as the exact head above; GitHub PR metadata independently reports the same head/base pair.
- PR #45 is **OPEN / DRAFT / UNMERGED** and GitHub reports it as mergeable. It has not been marked ready or merged.
- The original remote pre-rebase head `51c50936fe3684422331556879858cb6a5fe231c` and original worktrees were preserved. The new branch contains 29 replayed PR-specific commits plus the final lineage/evidence checkpoint commit.

### Final exact-head hosted verification

All required checks completed successfully for exact head `5c5196a8cf355d1785f96a908d4c4da0d5824f71`:

- Guardian CI — Format, check, test, Clippy: **PASS** (run `50448083667`).
- Guardian Rust 1.88 MSRV: **PASS** (run `50448083667`).
- CodeQL Rust: **PASS** (run `50448083600`).
- CodeQL Actions: **PASS** (run `50448083600`).
- Third-party license policy — Deny unapproved licenses and preserve attributions: **PASS** (run `50448083738`).
- Aggregate CodeQL status: **PASS**.

These hosted jobs verify the Guardian repository baseline at this exact commit. They do not transform the separate local B0 candidate tests into production assurance or prove a real authenticator ceremony.

### Final local documentation verification

- Four substantive B0/design documents scanned: `docs/B0_SECURITY_REVIEW_PACKAGE.md`, `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`, `docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md`, and `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`.
- Markdown links: **58 scanned; zero broken relative links**.
- Literal escaped-newline/hyphen artifact scan: **zero matches**.
- Document structure: **PASS** — 1,138 lines and 46 level-two sections across the four substantive documents.
- `cargo fmt --all -- --check`: **PASS**.
- `git diff --check` against exact PR #44 base: **PASS**.
- PR #45 unique changes remain documentation-only. No Rust source/tests, dependencies, Cargo manifests/lockfiles, workflow, runtime, credentials, host permissions, UHID configuration, or GitHub repository settings changed.

### Final security / decision status

- **B0 remains PARTIAL / BLOCKED.** The strict duplicate-key validator remains isolated and is not integrated into Guardian. Independent third-party security review is not complete. API-level serialized Required-option tests are outstanding. No real interactive Debian 13 browser ceremony, physical FIDO2 control ceremony, SyntraKey UHID/CTAP2/ClientPIN browser ceremony, production credential lifecycle, or formal BE/BS policy decision has been completed.
- The exact `webauthn-rs` 0.6.3 archive declares Rust 1.89/MPL-2.0 and is incompatible with Guardian's current Rust 1.88 MSRV. Version 0.5.5 declares Rust 1.88/MPL-2.0 but remains evaluation-only; neither is selected or approved. No dependency or MSRV change was made.
- SyntraKey remains an optional separate authenticator-side component. `soft-fido2` remains an AGPL-3.0 reference, not an approved dependency; `passkey-rs` retains the documented Linux HIDRAW-client/UHID-server and ClientPIN feature gap. No SyntraKey source, repository, service, package, or prototype was created.
- This final checkpoint supersedes only the prior December 19 remote-handoff instruction that said PR #45 was local-only. Earlier dated B0 observations remain historical evidence and are not rewritten as current test results.
- PR #45 remains **OPEN / DRAFT / UNMERGED**. No dependency adoption, implementation, production integration, release, or merge is authorized by this checkpoint.

## Incremental checkpoint — 2026-12-20: PR #45 SyntraKey assessment aligned to verified PR #44

### Parent verification and rebase provenance

- PR #44 exact head `7083de33a674ec92689132df8cbf142cbf1f56cf` was revalidated before this rebase. Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party License Policy all completed successfully on that exact head. PR #44 remains **OPEN / DRAFT / UNMERGED**.
- PR #45 remote branch was verified at exact pre-rebase head `865c24a60946d86641b87664cc3490d1df81ace9`; its GitHub base was PR #44 exact head `7c6b2f3952645fc6412fb4c8697e5207d727f1b2`. The isolated local worktree was clean before mutation.
- PR #45 had exact old merge base `7c6b2f3952645fc6412fb4c8697e5207d727f1b2`. Replayed all 32 PR-specific commits onto PR #44 exact head `7083de33...`; final local rebased head before this checkpoint is `aac3a2d68e29a7d20d807caaba11bb52f691b4be`, with exact merge base `7083de33...`.
- Resolved two documentation conflicts without deleting history: (1) preserved both PR #44's December 20 parent-stack checkpoint and PR #45's historical December 14 checkpoint in the append-only log; (2) reconciled the shared implementation-plan header to identify PR #44 `7083de3...` as the immediate parent and PR #43 `1f9086e...` as the amended design parent. The replayed PR #45 feature material was retained.
- Updated the current parent pointers in `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`, `docs/B0_SECURITY_REVIEW_PACKAGE.md`, and `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` to PR #44 exact head `7083de33...`; the design parent pointer remains PR #43 exact head `1f9086e...`. Earlier dated checkpoint entries are historical and remain unchanged.

### Scope and B0 status

- PR #45 remains documentation-only across five files: `docs/B0_SECURITY_REVIEW_PACKAGE.md`, `docs/DEVELOPMENT_CHECKPOINTS.md`, `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`, `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`, and `docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md`.
- No Rust source/tests, dependencies, lockfiles, credentials, workflows, packages, UI, service, IPC, runtime behavior, UHID configuration, device permissions, production authorization, or SyntraKey prototype changed.
- SyntraKey remains a separate optional authenticator-side design, not an approved implementation or dependency. `soft-fido2` and `passkey-rs` remain references with the documented licensing/feature constraints; neither is selected or approved.
- B0 remains **PARTIAL / BLOCKED**. Independent third-party security review, API-level Required-UP/UV regression tests, real Debian 13 browser/key ceremonies, SyntraKey UHID/CTAP2/ClientPIN interoperability, production credential lifecycle, and final BE/BS policy decision remain outstanding. Linux Mint 22.3 host observations are not represented as Debian 13 evidence.
- No implementation, dependency adoption, credential handling, production integration, grant issuance, merge, release, or SOC 2 certification claim is authorized by this documentation rebase.

### Validation and remote handoff

- Pre-rebase local document validation passed for all four substantive design/B0 documents; after parent metadata synchronization, all relative Markdown links and structural checks must be rerun.
- `git diff --check`, no-conflict-marker scan, exact parent merge-base check, and private-machine-identity publication guard must pass before push.
- PR #45 remains **OPEN / DRAFT / UNMERGED**. Its new exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party License Policy checks are required after push; old-head checks do not count.

## Incremental checkpoint — 2026-12-20: PR #45 rebased onto cookie-safe PR #44

### Parent verification and rebase provenance

- PR #44 corrected head `ccc059b1e413a867c1d9e37185878f3c56b192e9` passed its exact-head hosted workflows before this rebase: Guardian CI, CodeQL (Rust and Actions), and third-party License Policy all **PASS**. PR #44 remains **OPEN / DRAFT / UNMERGED**, based on PR #43 `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc`.
- PR #45 remote branch was re-read at exact old head `9857918ce1674d43ea66a0a862b1504710614998`; GitHub PR base was old PR #44 head `7083de33a674ec92689132df8cbf142cbf1f56cf`. The isolated local worktree was clean before rebase.
- Replayed all 33 PR #45-specific commits from old parent `7083de33...` onto corrected PR #44 head `ccc059b...`. The exact new merge base is `ccc059b1e413a867c1d9e37185878f3c56b192e9`; 33 PR-specific commits are present.
- The only rebase conflict was append-only `docs/DEVELOPMENT_CHECKPOINTS.md`; retained PR #44's new localhost cookie-session correction and PR #45's historical December 14 checkpoint without deleting either. The embedded `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md` already inherited the no-cookie rule from corrected PR #44.
- Updated the current parent pointers in the SyntraKey foundation assessment, B0 security review package, and embedded implementation-plan header to PR #44 exact head `ccc059b...`. The amended design parent remains PR #43 exact head `1f9086e...`. Earlier dated parent references in historical checkpoint records remain unchanged.
- Local rebased head before this final metadata/checkpoint commit: `447c5472defc6e9778730d572d0fd4e5461b9805`.

### Scope and B0 status

- PR #45 remains documentation-only across five files: the B0 review package, append-only checkpoint log, embedded Slice B plan, SyntraKey foundation assessment, and required UP/UV matrix.
- The implementation plan now carries the explicit localhost no-cookie rule: do not set or accept cookies as approval-session credentials; the non-ambient Authorization-header proof remains an unselected candidate and the HTTP approval surface stays disabled/non-authorizing if a safe mechanism cannot be demonstrated.
- No Rust source/tests, dependencies, lockfiles, credentials, workflows, packages, UI, service, IPC, UHID configuration, device permissions, runtime behavior, production authorization, or SyntraKey prototype changed.
- SyntraKey remains an optional separate authenticator-side concept; neither `soft-fido2` nor `passkey-rs` is selected or approved. Guardian RP candidates `webauthn-rs` 0.5.5/0.6.3 remain unselected; current Rust 1.88 policy and license concerns remain as documented.
- B0 remains **PARTIAL / BLOCKED**: independent third-party security review, API-level Required-UP/UV regression tests, interactive Debian 13 browser ceremony, physical FIDO2 control ceremony, SyntraKey UHID/CTAP2/ClientPIN interoperability, production credential lifecycle, and BE/BS policy decision remain outstanding.
- No implementation, dependency adoption, credential handling, production integration, merge, release, or SOC 2 certification claim is authorized by this rebase.

### Validation and remote handoff

- Re-run structure/relative-link validation on the four substantive documents; require `git diff --check`, no conflict markers, exact merge-base verification, clean worktree, and private-machine-identity guard before push.
- PR #45 remains **OPEN / DRAFT / UNMERGED**. Its new exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party License Policy checks are mandatory after push; previous-head checks do not count.

## Incremental checkpoint — 2026-12-22: local FIDO2 tooling availability — VERIFIED (host tooling only)

- The connected development host reports Linux Mint 22.3 (Zena); this is not the Debian 13 first-release target and must not be counted as Debian 13 acceptance evidence.
- Package verification confirms `fido2-tools`, `libfido2-1`, `libfido2-dev`, and `libfido2-doc` are installed at `1.14.0-1build3`; `pkg-config --modversion libfido2` reports `1.14.0`.
- The command-line tools `fido2-token`, `fido2-cred`, and `fido2-assert` resolve in PATH. The system includes `/usr/lib/udev/rules.d/60-fido-id.rules`, and the user belongs to `plugdev`.
- Read-only enumeration using `fido2-token -L` exited successfully but returned no authenticator. The current USB inventory contains no identifiable FIDO security key. Two HIDRAW nodes exist, but this observation does not identify them as authenticators.
- No authenticator was enrolled, reset, provisioned, or modified; no PIN was requested or entered. No udev rule, device permission, credential, repository dependency, runtime, or source code was changed.
- This verifies local FIDO2 tooling availability only. It does not establish physical authenticator support, WebAuthn registration/assertion, UP/UV behavior, ClientPIN behavior, browser interoperability, SyntraKey UHID/CTAP2 operation, or the Debian 13 acceptance matrix. B0 remains **PARTIAL / BLOCKED**.
- Next evidence gate: connect an actual FIDO2-capable authenticator and perform an explicitly approved, read-only discovery/metadata inspection first. Any credential creation, PIN operation, reset, or enrollment requires a separate explicit approval and a defined disposable/test RP.


## PR #45 current-parent rebase and physical/virtual authenticator decision — 2026-12-22

- PR #44's final pushed head at this checkpoint was a52fac284fcb922d8cfa06414987caabefeddeef. PR #45's historical unique chain contained 35 commits from old base ccc059b1e413a867c1d9e37185878f3c56b192e9; its remote head before this rebase was a07c475fa062f1f9082bd737a98ffa7c1dfe4f46.
- Rebased all 35 PR-specific commits onto exact PR #44 head a52fac284fcb922d8cfa06414987caabefeddeef. Append-only checkpoint conflicts were resolved by retaining both the complete current-parent evidence and the historical PR #45 records. Parent metadata and the Debian 13 vs Mint environment statement were reconciled to the current PR #44 plan.
- Unique feature diff remained five documentation files: docs/B0_SECURITY_REVIEW_PACKAGE.md, docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md, docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md, docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md, and append-only docs/DEVELOPMENT_CHECKPOINTS.md. No source, tests, dependencies, lockfile, credentials, workflows, package configuration, device permissions, kernel settings, or runtime behavior changed.
- Parent metadata in the assessment, security-review package, and implementation plan pointed to exact PR #44 head a52fac284fcb922d8cfa06414987caabefeddeef. The docs.rs version-list recheck was recorded in the plan: webauthn-rs 0.6.3 required Rust 1.89/MPL-2.0; 0.5.5 declared Rust 1.88/MPL-2.0 and remained an unselected B0 evaluation candidate. Soft-fido2's AGPL-3.0 license and passkey-rs's UHID/ClientPIN gaps remained explicit. No dependency was selected or approved.
- **Physical/virtual decision:** validate a dedicated physical FIDO2 security key first as the control authenticator, on the frozen Debian 13 Trixie/browser matrix. The key must itself support CTAP2 and the required authenticator-controlled UV method. Its private credential key is generated and retained inside the authenticator; do not copy key material or credentials onto an ordinary USB storage drive. A generic USB flash drive is not a FIDO2 authenticator. SyntraKey Virtual is a separate later software-authenticator track over Linux UHID, useful for controlled development/testing but not equivalent to tamper-resistant hardware or physical touch.
- **Read-only host refresh 2026-12-22:** Linux Mint 22.3 Zena, kernel 7.0.0-44-generic; Firefox 162.0.1; Chrome 159.0.8154.112. fido2-token, fido2-assert, and fido2-cred were installed at /usr/bin/; ykman was unavailable. fido2-token -L returned no authenticators. USB enumeration showed no recognizable FIDO2 key. /dev/hidraw0 and /dev/hidraw1 were root-owned mode 0600; /dev/uhid remained root:root mode 0600. No device permission/group/udev/kernel changes were made. No registration/assertion, ClientPIN, actual UP/UV, UHID, or Debian 13 test was performed.
- B0_SECURITY_REVIEW_PACKAGE.md was refreshed through 2026-12-22 but still stated independent review NOT YET PERFORMED. B0 remained PARTIAL / BLOCKED. Hardware absence, no interactive ceremony, no Debian 13, no SyntraKey prototype, no independent security review, and all approval/durability gates remained open.
- Documentation-only validation was recorded as required: git diff --check, feature-document relative Markdown link check, no conflict markers, exact merge-base verification, and private-machine-identity publication guard. Rust fmt/check/test/Clippy were not rerun because Rust/Cargo files did not change.
- Fresh exact-head hosted Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license-policy checks were still PENDING / UNVERIFIED until PR #45 was pushed and read back.

## PR #45 selected Yubico control-key model — manufacturer specification only; hardware BLOCKED — 2026-12-22

- The maintainer selected the Yubico Security Key C NFC as the intended external FIDO2 control authenticator. This is a model selection only; the key is not yet connected, enumerated, or tested. It does not select or approve a SyntraKey implementation, a Guardian RP library, or production credentials.
- Yubico's official specification lists USB-C 2.0, NFC (ISO 14443-3 Type A), FIDO HID, FIDO2 Level 2, CTAP 2.1, FIDO U2F, and 100 FIDO2 passkey slots. The product is FIDO-only and does not provide PIV, OpenPGP, OATH, Yubico OTP, or challenge-response. Manufacturer-declared capabilities are not local device evidence.
- The installed fido2-token(1) manual documents -L as authenticator enumeration and -I DEVICE as retrieving device information. It documents -S as set/configuration, -C as PIN change, and -R as reset without a confirmation prompt. The first hardware stage is read-only fido2-token -L then fido2-token -I DEVICE; do not run write/destructive operations or create/delete credentials during discovery.
- Any PIN setup/change or disposable credential creation requires separate explicit approval, a dedicated test RP, and local PIN entry by the maintainer. Never transmit or log a PIN. The required-UV acceptance oracle remains a signature-verified assertion with authenticator-data UP=1 and UV=1.
- USB-C is the first desktop transport test. NFC requires a compatible reader/client and is a separate acceptance result. Linux Mint results do not satisfy Debian 13 Trixie acceptance.
- No authenticator was enrolled, reset, provisioned, or modified. No device permission, udev rule, kernel setting, repository dependency, or runtime behavior changed. Hardware capability, ClientPIN/UV, browser registration/assertion, and Debian 13 support remain UNVERIFIED / BLOCKED.


## PR #45 rebased onto green PR #44 head — 2026-12-22

- PR #44 exact head fcf54f3e9622137e280e4777635f00d183482ab0 passed all required exact-head checks: Guardian CI (format/check/test/Clippy), Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, aggregate CodeQL, and Third-party License Policy.
- Rebased the 36-commit PR #45 feature chain from old base a52fac284fcb922d8cfa06414987caabefeddeef onto exact PR #44 head fcf54f3e9622137e280e4777635f00d183482ab0. The final rebased feature tree before this checkpoint append was d33b537069019e03a667934a5339ca9bfab0e382.
- The rebase conflict in docs/DEVELOPMENT_CHECKPOINTS.md was resolved append-only: retained PR #44's B8 display-integrity checkpoint and PR #45's historical SyntraKey checkpoint. No dated evidence was discarded.
- The exact PR #45 feature diff against the new base is five documentation files: docs/B0_SECURITY_REVIEW_PACKAGE.md, docs/DEVELOPMENT_CHECKPOINTS.md, docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md, docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md, and docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md. No Rust source, tests, Cargo files, dependencies, workflows, permissions, credentials, or runtime behavior changed.
- Current parent metadata in the B0 package, implementation plan, and foundation assessment now points to fcf54f3e9622137e280e4777635f00d183482ab0. Older dated checkpoint entries retain their historical parent SHAs.
- The physical control model remains the Yubico Security Key C NFC, selected by the maintainer but not yet connected or tested. Read-only fido2-token -L / -I DEVICE discovery is the first hardware step. PIN setup/change, reset, and credential write operations require separate explicit approval. B0 remains PARTIAL / BLOCKED.
- Local documentation validation after rebase: git diff --check PASS; all five changed files are Markdown-only; relative Markdown link check PASS; conflict-marker scan PASS; exact merge-base PASS. No Rust tests rerun because no Rust/Cargo files changed.
- The original remote PR #45 branch head was a07c475fa062f1f9082bd737a98ffa7c1dfe4f46 and the post-rebase checkpoint push was performed with a lease. Fresh hosted CI/MSRV/CodeQL/license checks on the final amended head remain mandatory; earlier PR #45 checks do not carry forward.


## PR #45 model-selection consistency review — 2026-12-22

- Second-pass review found older passages and the UV matrix still described the Yubico Security Key C NFC as a proposed candidate, although the maintainer has selected this exact model.
- Updated the foundation recommendation and UV-SK-00/UV-SK-01 acceptance rows to state the selected model consistently. The wording continues to distinguish manufacturer-declared features from local evidence, makes USB-C the initial transport, and keeps NFC as a separate reader/client test.
- This does not claim that the key is purchased, connected, enumerated, or validated. No actual CTAP discovery or WebAuthn ceremony has occurred; no credential/PIN/reset operation is authorized.
- Documentation-only changes; no Rust source, tests, dependencies, runtime, device settings, or credentials changed. B0 remains PARTIAL / BLOCKED pending physical hardware, signed UP/UV validation, exact browser/RP tests, Debian 13 acceptance, and independent review.


## Final PR #45 parent synchronization to expanded PR #44 acceptance plan — 2026-12-23

- Starting PR #45 head 852d35d1c215df31a02e66f7464070c6f9ee86a2; synchronized PR #44 parent head cb2810f3a5c8515dc8954c483dbee3af13ba5a75, whose design parent remains PR #43 exact head be0a0e17b5340e90895461a0b924e2db562be0e2.
- Used a normal merge commit; no force-push or history rewrite. Preserved the PR #45 checkpoint suffix and its two prior privacy-redaction edits while incorporating PR #44's expanded acceptance checkpoint.
- Updated current parent metadata to PR #44 exact head cb2810f3a5c8515dc8954c483dbee3af13ba5a75 in the implementation plan, SyntraKey foundation assessment, and B0 security review package.
- The embedded plan now carries PR #44's explicit acceptance tests for inconsistent/rollback-suspect trusted time, crossOrigin true/non-boolean, any topOrigin, iframe attempts, localhost cross-port cookie isolation, and absent/stale/wrong-session/request/principal/document Authorization proofs.
- Reconfirmed physical FIDO2 status: intended control-test path, not validated or supported. Exact Debian 13/browser/key registration and assertion with required UV remain necessary before support can be claimed.
- No physical key, USB media, PIN, credential, kernel permission, UHID device, dependency, source, or runtime was modified. B0 remains PARTIAL / BLOCKED; independent review and real ceremonies remain outstanding.
- Fresh exact-head hosted checks and Codex review are required for this final parent-synchronized head. No merge, dependency adoption, implementation, or production use is authorized.



## Incremental checkpoint — 2026-12-23: PR #44 session-proof lifecycle acceptance

- The exact-head Codex review of PR #44 commit cb2810f3a5c8515dc8954c483dbee3af13ba5a75 cleared the prior clock, origin/embedding, and localhost cookie/session-proof rejection gaps, and identified one remaining lifecycle-coverage omission.
- Added a dedicated session-proof lifecycle/secrecy acceptance row: the proof must never appear in URLs/query/fragments, Referer, localStorage/sessionStorage/IndexedDB, browser console, or application/error/crash logs.
- Added deterministic invalidation cases for cancellation, proof rotation, credential/principal revocation, session replacement, and rejection of proof bound to the wrong host or challenge. Any old/invalid proof must yield no verified result.
- These are future implementation tests for a still-unselected, unimplemented non-ambient session-proof candidate. No token, HTTP service, browser storage, code, dependency, credential, or runtime behavior was implemented.
- Documentation-only update; exact-head CI, CodeQL, license policy, and Codex review must be rerun after push.


## Incremental checkpoint — 2026-12-23: PR #45 parent advanced to PR #44 lifecycle checkpoint

- PR #44 current exact head is `cc9abbde9240a06de94ffd3197bc2c40084edd55`, which adds the session-proof lifecycle/secrecy acceptance row to the Slice B plan. The prior PR #45 base was `cb2810f3a5c8515dc8954c483dbee3af13ba5a75`.
- The PR #45 worktree incorporates the current PR #44 branch through a normal merge commit. No force-push or history rewrite is used; the previous PR #45 checkpoint history and PR #44 lifecycle checkpoint are both retained.
- Updated the current-parent metadata in the Slice B implementation plan, SyntraKey foundation assessment, and B0 security review package to the exact PR #44 head above.
- PR #45 remains DRAFT / OPEN / UNMERGED. This is parent synchronization only; SyntraKey remains PARTIAL / BLOCKED and no authenticator implementation, dependency adoption, credential ceremony, service, or production integration is authorized.
- Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL, license-policy, and review results are required after the synchronized head is pushed.



## Incremental checkpoint — 2026-12-23: PR #44 session-proof scope/trust invalidation

- The exact-head Codex review of PR #44 commit cc9abbde9240a06de94ffd3197bc2c40084edd55 identified one remaining lifecycle omission: a session proof itself must be revoked when approval scope/document digest or trust epoch changes while the browser session is still open, not merely rely on challenge invalidation.
- Expanded the session-proof lifecycle acceptance row with scope/document-digest change and trust-epoch change during an open browser session.
- The required outcome explicitly revokes the old proof; it must be unusable and yield no verified result after either transition.
- Documentation-only. No session token, browser service, credential, source, dependency, or runtime behavior is implemented.
- Fresh exact-head CI, CodeQL, license policy, and Codex review are required after this follow-up.


## Incremental checkpoint — 2026-12-23: PR #45 parent advanced to PR #44 scope/trust invalidation checkpoint

- PR #44 current exact head is `e2dbde2224774801dd8a8e3c002bc4e581ab6bca`; it adds mandatory session-proof invalidation when the authorization scope/document digest or trust epoch changes during an open browser session. Its prior head was `cc9abbde9240a06de94ffd3197bc2c40084edd55`.
- PR #45 incorporates the current parent through a normal merge commit. Previous PR #45 history and both PR #44 lifecycle checkpoints are preserved; no force-push or history rewrite is used.
- Updated current-parent metadata in the Slice B implementation plan, SyntraKey foundation assessment, and B0 security review package to `e2dbde2224774801dd8a8e3c002bc4e581ab6bca`.
- PR #45 remains DRAFT / OPEN / UNMERGED. SyntraKey remains PARTIAL / BLOCKED; no authenticator implementation, dependency adoption, credential ceremony, service, or production integration is authorized.
- Fresh exact-head Guardian CI, Rust 1.88 MSRV, CodeQL, license-policy, and review results are required after push.


## Incremental checkpoint — 2026-12-23: clarify remaining selected-key validation step

- Codex reviewed PR #45 head b56417ee419983fd5d6fc418b8add0baea51e171 and asked to distinguish the already selected Yubico Security Key C NFC model from the remaining validation task.
- Replaced the ambiguous instruction to "identify" a dedicated key with the accurate next step: freeze the exact Debian 13/browser/key matrix, then obtain and validate the already selected Yubico Security Key C NFC for CTAP2 and required UV on that matrix.
- The wording explicitly preserves the fact that the model is selected but not yet connected, enumerated, or validated. No purchase, device setup, PIN, credential, USB storage, permission, UHID, dependency, or runtime action occurred.
- Documentation-only correction; SyntraKey remains PARTIAL / BLOCKED, and support is not claimed until the real compatibility ceremony passes.
- Fresh exact-head workflows and Codex review are required after push.



## Durable dispatch/revocation linearization second-pass review — 2026-12-22

- Reviewed the existing cross-slice docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md against the newer Slice B approval design, technical acceptance register, and test-only capability coordinator semantics. No duplicate Slice C document was created.
- Found an ambiguity: the durable plan serialized reservation and revocation but did not make clear whether a previously reserved/prepared operation could still be dispatched after revocation. Reservation is only a budget hold; it must not be treated as authority to invoke a real side-effect adapter.
- Added a distinct durable Prepared-to-DispatchStarted linearization transaction immediately before any adapter call. It revalidates grant generation/state, expiry, revocation version, trust epoch, request/scope digest, idempotency key, cancellation, and reservation state; appends required evidence; and returns a one-use dispatch permit only after commit.
- Defined the race: revoke/expiry/cancel wins first -> no dispatch permit and no adapter call; dispatch-start commits first -> that one attempt is in-flight, and later revocation blocks future work but cannot retract it. Crash after start with no definitive result becomes OutcomeUnknown; no blind retry/refund. ProvenNotStarted requires trusted adapter proof, never an agent/caller-selected enum or generic exception.
- Added required durable schema, crash/recovery, race, duplicate-start, stale-generation, mismatch, and idempotent-reconciliation test gates, plus an acceptance-register finding. The existing capability coordinator remains test-only simulation; this does not authorize production side effects.
- Local change scope is documentation-only. No source/tests, dependency, Cargo file, SQLite store, credentials, permissions, workflow, or runtime behavior changed. All new implementation/test gates remain NOT IMPLEMENTED / UNVERIFIED.


## Dispatch permit ownership contract review — 2026-12-23

- A second-pass API review found that the durable dispatch plan described a crate-private "one-use" permit but did not spell out the Rust type/ownership constraints that future implementation must enforce.
- Tightened the required contract: the permit is opaque and must not implement `Clone`, `Copy`, `Serialize`, or `Deserialize`; the sole host-owned adapter entry point consumes it by value and returns only a receipt/outcome, never the permit.
- Added an API-level compile-fail/trait-bound acceptance gate to prove non-duplication and non-reuse after move. This is a future implementation requirement, not evidence that the mechanism already exists.
- Documentation-only change. No source, tests, dependencies, credentials, permissions, database, workflow, adapter, or runtime behavior changed. Guardian PR #106 remains a draft; all implementation gates remain NOT IMPLEMENTED / UNVERIFIED.


## Incremental checkpoint — 2026-12-23: PR #106 synchronized to latest SyntraKey/B0 parent

- PR #45 exact current parent is `b56417ee419983fd5d6fc418b8add0baea51e171`, which itself includes PR #44 exact head `e2dbde2224774801dd8a8e3c002bc4e581ab6bca`.
- PR #106 incorporates the updated PR #45 branch through a normal merge commit. The full parent checkpoint history, including PR #45's prior redactions and the two PR #44 session-proof lifecycle updates, is preserved. The two PR #106 dispatch-design checkpoints are retained after the parent history; no force-push or history rewrite is used.
- The unique PR #106 changes remain documentation-only: `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md`, `docs/PHASE_B_TECHNICAL_ACCEPTANCE_REGISTER.md`, and this append-only checkpoint log. No source change is unique to PR #106; the inherited canonical-document Unicode validation remains part of the parent PR #45 diff.
- Dispatch remains design-only. Prepared is a budget hold, begin_dispatch is the durable linearization point, the opaque permit is consumed by the host adapter, and uncertain outcomes remain OutcomeUnknown. No production adapter, SQLite implementation, credential, permission, or real side effect is authorized.
- PR #106 remains OPEN / DRAFT / UNMERGED. B0 remains PARTIAL / BLOCKED. Fresh exact-head hosted checks and review are required after push.


## Incremental checkpoint — 2026-12-23: PR #106 synchronized to PR #45 physical-key wording clarification

- PR #45 advanced to exact head `e2d8f9d34d6d39c497ac84ac3f82c61dec635075` with a documentation-only clarification that the Yubico Security Key C NFC is the intended model for future compatibility testing, while CTAP2/required-UV support remains unvalidated until tested on the exact Debian 13/browser matrix.
- This parent update is incorporated by a normal merge commit. Prior PR #106 and PR #45 histories are preserved; no rebase or force-push.
- No dispatch source or production adapter is added. PR #106 remains OPEN / DRAFT / UNMERGED, and all dispatch implementation gates remain in force.


## Incremental checkpoint — 2026-12-23: denied pre-dispatch reservations receive a distinct terminal state

- Codex review of PR #106 identified that the design required Prepared reservations to be cancelled/released when revocation, expiry, cancellation, or scope invalidation wins before `begin_dispatch`, but the listed states had no distinct cancellation state. `ProvenNotStarted` cannot represent this path because the adapter is never called.
- The durable plan now defines `Cancelled` as terminal and reachable only from `Prepared`. Cancellation, evidence append, and exact-once reserved-budget release are one immediate transaction; reserved decreases, spent remains unchanged. CAS row-count mismatch or evidence/accounting failure aborts the state change and blocks the coordinator for reconciliation.
- Updated the reservation state list, dispatch/revocation rules, and acceptance criteria; added register section 25 with required denial, accounting, replay, race, and fault tests.
- Design-only checkpoint. No code, schema migration, credential flow, adapter, runtime dispatch, or side-effect path was added. PR #106 remains OPEN / DRAFT / UNMERGED.





## Guardian Phase B Slice C isolated durable-store checkpoint — 2026-12-23

- Implemented a new standalone `phase-b-store/` crate on a separate child branch based exactly on PR #106 head `bde53f3810c393b91fcb9ab9083498eb0e05a30b`. PR #106's original worktree was restored clean and remains untouched.
- The reviewer crate's root `Cargo.toml` / `Cargo.lock` and Rust 1.88 MSRV remain unchanged. The store is a separate Rust 1.89 package pinning rusqlite 0.41.0 + bundled libsqlite3-sys 0.39.1 (SQLite 3.54.1), with a startup runtime guard requiring SQLite >=3.54.0. Debian system SQLite is not used by this bundle.
- Added schema/migration v1 for metadata, principals, authenticator credential records, approval challenges, authorization events, grants, reservations, and evidence events; strict SQL constraints/triggers enforce foreign-key/reference integrity, unique request/credential/challenge links, challenge/event binding, one-time challenge consumption, append-only event records, and allowed reservation transitions.
- Implemented restrictive directory/database/sidecar preflight, database and parent-directory fsync on initial creation, WAL + FULL sync, foreign keys, trusted_schema=OFF, bounded busy timeout and evidence retention, IMMEDIATE write transactions, evidence chain, one-snapshot startup integrity checks, and explicit schema/application-id validation.
- Nineteen local tests pass at this checkpoint. They cover the above constraints, rollback after an actual SQLite constraint failure, thread-level independently opened connection serialization, sidecar symlink rejection before SQLite open, tamper/integrity checks, and re-open persistence. Final exact-snapshot gates are now verified: Rust 1.89 and stable format/test/strict Clippy PASS; 19 tests on each; RustSec audit PASS (41 locked dependencies); deny-by-default license check PASS with two unused inherited allowance warnings; YAML validation and diff check PASS. Hosted checks remain pending until the new PR workflows complete.
- `cargo audit --file phase-b-store/Cargo.lock` PASS; `cargo deny --manifest-path phase-b-store/Cargo.toml --config deny.toml check licenses` PASS. Dedicated two-toolchain CI and store-specific audit/license workflow steps have been added locally; hosted results are not yet available.
- Explicitly not implemented: WebAuthn, credentials APIs, approval UI/IPC, trusted time, anti-rollback anchor, backup/restore, grant coordinator APIs, persisted handles, dispatch permits, real adapters or side effects. Evidence hash chain is unkeyed and its head is stored in the same database; it is not tamper-proof against privileged DB rewrite. Service identity/state-directory provisioning and process crash/storage fault/restore acceptance remain open.
- No SQLite package was added to Guardian's main binary, no root lockfile/MSRV change was made, and no DB was installed or initialized on the live host. Slice C is IN PROGRESS / PARTIAL.


## Guardian Slice C process-level crash/recovery checkpoint — 2026-12-23

- Created a new child worktree and branch from exact PR #107 head `6876819919e1d91cdbe88803509b0109b2e1a8f0`; the PR #107 worktree, commit, and branch remain untouched.
- Added a test-harness worker that is inert in the normal test run and is invoked in a child test process using explicit mode/environment inputs. Child process termination uses `std::process::exit` to bypass Rust destructors.
- Case 1: the child exits after inserting a row inside an open IMMEDIATE transaction and before commit. Parent reopens the store and verifies the uncommitted row is absent, evidence sequence remains zero, and store integrity passes.
- Case 2: the child commits an evidence event and exits before acknowledgement. Parent reopens the WAL-backed store and verifies the event, sequence, head, and evidence chain are consistent.
- Exact local verification on Rust 1.89.0: `cargo fmt` applied; `cargo test --locked` **PASS (22 tests)**; strict all-target Clippy `-D warnings` **PASS**; `git diff --check` **PASS**.
- These tests establish only the two exercised process-exit/reopen boundaries. They do not establish power-loss durability, storage-I/O fault handling, exhaustive transaction-boundary recovery, backup/restore safety, anti-rollback, or production readiness. Slice C remains **PARTIAL / NOT INTEGRATED**.
- PR #107 parent head `6876819` has all nine hosted checks green. The follow-up branch requires fresh hosted checks on its own exact commit. No merge, root manifest/lockfile change, live DB, credentials, service identity, permissions, or side-effect integration.


## Guardian Slice C multi-process writer serialization checkpoint — 2026-12-23

- Created a separate child worktree from exact PR #108 head `27a19ef14158fb0d532d53e68d25124f4766d6af`; PR #108's branch/worktree and PR #107 remain untouched.
- Extended the inert child test worker with a `concurrent_append` mode. The parent launches four independent OS processes concurrently against one pre-initialized store; each opens with a bounded two-second SQLite busy timeout and appends one evidence event.
- The parent waits for all four processes, reopens the store, verifies exactly four events with contiguous unique sequence numbers, correct previous-digest links, matching metadata sequence/head, and a valid full evidence chain.
- Exact local verification on Rust 1.89.0: package format check **PASS**; `cargo test --locked --manifest-path phase-b-store/Cargo.toml` **PASS (23 tests)**; strict all-target Clippy `-D warnings` **PASS**; `git diff --check` **PASS**.
- This is one bounded four-process workload, not sustained/high-contention stress, multi-host coordination, power-loss durability, or storage-I/O fault evidence. Slice C remains **PARTIAL / NOT INTEGRATED**.
- Requires a new hosted check set on this follow-up head. No PR merge, dependency/root manifest/lockfile change, service identity, DB installation, credentials, permissions, real adapter, or side effect.


## Guardian Slice C controlled SQLite-failure checkpoint — 2026-12-23

- Created a separate worktree/branch based on exact PR #109 head `3e7015e16b9a5a945b8f1948c808df59ea5dd583`; prior PR #107/#108/#109 worktrees and PR heads remain untouched.
- Added two deterministic, SQLite-level failure tests. `sqlite_page_limit_failure_rolls_back_and_store_recovers` sets a connection-local page limit to force exact `SQLITE_FULL`/`DiskFull` during a large insert; the transaction rolls back, no principal or evidence-head mutation remains, and a fresh reopened store accepts a later append. `sqlite_query_only_rejection_is_atomic_and_store_recovers` turns on SQLite `query_only` to force exact `SQLITE_READONLY`/`ReadOnly` during evidence append; no event/head mutation occurs, and after removing the test-only setting and reopening, a later append succeeds.
- These are controlled SQLite engine simulations only. No filesystem was filled or remounted; no device/media, host permissions, service identity, system SQLite, credentials, live database, or external effect was changed. They do not prove physical disk-full/read-only-mount/media-I/O/power-loss behavior.
- Local Rust 1.89.0 package test result: **25 passed, 0 failed**. Strict Clippy and final format/whitespace gates pending at this recorded point; fresh hosted store toolchain, CodeQL, MSRV, RustSec, and license checks remain required on the final head.
- Slice C remains **PARTIAL / NOT INTEGRATED**. Backup/restore, anti-rollback, power-loss, real storage I/O fault injection, dedicated service identity/confinement, production coordinator APIs, adapter integration, and independent review remain open. No merge or side effect is authorized by this checkpoint.


## Guardian Phase B backup/restore/anti-rollback protocol refinement — 2026-12-23

- Created a separate documentation worktree/branch from exact PR #110 head `58a81d7551d821c5687e475809526aae9ea26005`; PR #106–#110 source branches and worktrees remain untouched.
- Reviewed the existing §12 requirements and refined them into `docs/PHASE_B_BACKUP_RESTORE_ANTIROLLBACK_PROTOCOL.md`: consistent SQLite online backup, staged manifest/digest/signature, independent monotonic anchor, database/anchor pending-state reconciliation, fail-closed restore, stale snapshot rejection, offline rebootstrap, and crash/restore test matrix. The parent plan now links this protocol supplement.
- Confirmed from the pinned `rusqlite 0.41.0` package metadata/source that its online backup module is feature-gated by `backup`; the current isolated store enables `bundled` only. The optional feature has not been enabled and no dependency/lockfile change was made.
- Crucial unresolved design issue is cross-store atomicity: SQLite and an independent anchor cannot be assumed to commit atomically. The protocol explicitly blocks ambiguous pending transitions and requires an authenticated monotonic anchor/reconciliation design; no automatic abort/rollback is permitted based only on a database snapshot.
- Design only: no backup, restore, encryption, signature, anchor service, key, service identity, permission, database, or runtime path implemented. Stale snapshot detection and rollback-resistant recovery remain **NOT IMPLEMENTED / UNVERIFIED**; no production readiness or compliance claim.


## Incremental checkpoint — 2026-12-23: staged SQLite snapshots independently reopened read-only before publication

- PR #113 now inherits the latest PR #112 parent `a115c704bb039cd95e04b2863b8f4a6b1fd0c64d`, including the terminal pre-dispatch cancellation design, the 100,000-event evidence cap, the bounded two-second SQLite writer timeout, and deterministic storage-fault tests.
- The online-backup writer connection is closed before verification. The staging path is then reopened with `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NOFOLLOW`; the verifier checks SQLite `application_id`, `user_version`, decoded store metadata/schema version, database integrity, foreign-key integrity, and the evidence chain before publication.
- A regression test rejects both a wrong application ID and an unsupported user version; the existing successful snapshot path now exercises the independent read-only verifier.
- Local Rust 1.89.0 verification on this merged worktree: 34/34 tests PASS; formatting check PASS; strict all-target Clippy with `-D warnings` PASS; `git diff --check` PASS. Generated Cargo target artifacts will be removed after publication.
- The three earlier snapshot review findings remain covered: 256 MiB page-budget coverage, directory sync on NotFound rollback, and explicit cleanup with an observable uncertainty error. Snapshot scope remains a verified copy only; restore/anti-rollback and production integration are not implemented or authorized.
