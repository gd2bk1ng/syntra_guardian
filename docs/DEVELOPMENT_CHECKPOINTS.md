# Development Checkpoints

**Purpose:** Maintainer-facing, append-only project handoff record for live Guardian development. Add a new dated checkpoint when a meaningful branch, commit, verification, review, merge, or release-gate state changes. Do not replace historical results with newer ones; retain exact commit identities and label unverified items explicitly.

**Important boundary:** This is a manually maintained repository document. It is not a Guardian runtime checkpoint, durable agent memory, audit log, tamper-resistant evidence store, or SOC 2 control by itself.

## Current resume checkpoint — 2026-12-14

### Mainline and synchronization

- Repository: `gd2bk1ng/syntra_guardian`.
- Current remote `main`: `fd5add933a629312aec7d0fa0219f859e4fa680e`.
- Local `main` branch ref on `SYNTRA-RIG-01` was advanced by fast-forward from `52ebdcdae7ad5b8e9ff7146f8439ddbe67b86150` to the exact `origin/main` SHA above. The old local ref was 48 commits behind and had no local-only commits.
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

- The primary working directory `SYNTRA-RIG-01/syntra_guardian` remains on `docs/g3-4-installation-packaging` at `188cb7107de1345e62d4669d26aaa6775ba0ad69`; it was not switched or reset.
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


## Development checkpoint — 2026-12-28: SyntraKey physical acceptance, PR gates, and host inventory

### Repository baseline and safe merge

- Guardian `main` at the start of this checkpoint was `7d52b5d6119e9beeeeed3bf32d665c5f89a4919b`.
- Independent dependency PR #160 (`libc` 0.2.191 → 0.2.192; Cargo.lock-only) passed its exact-head Guardian CI, Debian 13 installation lifecycle, RustSec dependency audit, third-party license policy, and CodeQL workflows. It was merged by rebase after GitHub rejected squash merges for this repository. Merge commit and verified `main` head: `7b1da563e982882f03ad2336f3199bb7a287757d`.
- No SyntraKey implementation PR was merged. The #154–#159 → #161 → #162 sequence remains open/draft and dependent on earlier PR heads.

### SyntraKey acceptance and exact-head checks

- Physical Firefox ESR + Yubico Security Key 5C NFC acceptance passed on the Debian 13 Syntra OS test host using the isolated candidate bridge. Verified behavior included registration/authentication, authenticator UP+UV, provider-side signature verification, wrong-challenge rejection, replay rejection, and signature counter 3. This is not FIDO certification or production-service deployment.
- Chromium conformance is against a virtual CTAP2 authenticator; it is not physical Chrome/YubiKey acceptance.
- Exact-head recorded PR workflows: #155 all four successful; #156's RP-service workflow fails on the stable job at the dependency-license step; #157 all four successful; #158 all four successful; #159 all five successful; #161 all four successful; #162 five of six successful.
- PR #156 and #162 both inherit `webauthn-rs-proto 0.6.3` declaring MPL-2.0. The RP-service-specific cargo-deny license gate rejects it because MPL-2.0 is not an approved project license. The general Third-party License Policy workflow passing does not override this separate RP-service dependency graph check. Do not add MPL-2.0 to the allowlist or create a broad exception simply to get green CI.
- PR #162 exact head `6cc7a8b1df835bb02219c23cbce6f8ba604cca14`: Guardian CI, durable-store, Debian 13 systemd acceptance, CodeQL, and general third-party license policy succeeded; the stable RP-service job failed at `Enforce RP-service dependency license policy`. The Rust 1.89 RP-service job passed. Stable format/check/test/Clippy steps were skipped after license enforcement failed.
- PR #162's durable-store open checks and evidence-chain verification are only on the unmerged PR branch. They do not establish freshness or anti-rollback. The chain is unkeyed SHA-256; old valid DB replacement or valid suffix truncation requires an independent trusted checkpoint to detect reliably.
- The proposed external anchor remains design-only. The protocol must handle pending/committed state, compare-and-advance, readback, crash reconciliation, fail-closed startup, stale restore, anchor loss, and offline rebootstrap. Do not assume SQLite and an external anchor commit atomically.
- Filesystem-specific durability and power-loss behavior remain unverified. WAL/`synchronous=FULL` settings alone are not proof of crash consistency. Candidate `SWA1` remains an unauthenticated evaluation envelope and is not the durable-store or RP-service protocol.
- No production provider has been selected. `structured-webauthn` 0.1.1 was evaluated as an Apache-2.0/Rust-1.99 candidate only; the provider-neutral adapter boundary must remain stable.

### Live host inventory — read-only

- Development host `gd2bk1ng-Alice-Key`: Linux Mint 22.3 (Zena), kernel `7.0.0-56-generic`, amd64, 7.6 GiB RAM, Rust 1.99.1 active and Rust 1.89.0 installed. No `/dev/tpm*` node appeared in the inspection; `tpm2_getcap` was not installed.
- Syntra OS test host `syntra`: Debian GNU/Linux 13 (Trixie), kernel `6.12.117+deb13-amd64`, amd64, 3.7 GiB RAM, no Rust/Cargo installed. `/dev/tpm0` is present; `tpm2_getcap` is not installed, so TPM capabilities remain unverified.
- Keep the two hosts distinct. The physical Firefox/YubiKey acceptance was performed on the Debian 13 test host. The development host currently runs Mint 22.3; do not describe it as Debian.
- Both Remote Desktop Commander device entries were online during the inventory. The inventory's Git checkout discovery fragment had a shell-quoting error. Its printed checkout paths and Git state are invalid; local repository presence, branch, HEAD, dirty state, and synchronization with GitHub remain **UNVERIFIED**. Do not fetch, rebase, switch, or overwrite local state until a corrected inventory preserves and records any dirty work.

### Next actions

1. Resolve the provider/license decision without changing the project's approved license policy.
2. Fix and recheck the dependency stack sequentially; only merge a PR when its exact head, parent chain, review scope, and required checks are verified.
3. Verify the test-host TPM capabilities before choosing any anchor backend; do not assume it supports a secure monotonic/compare-and-advance primitive.
4. Complete crash/restart, power-loss, backup/restore, stale-restore, anchor-loss, and offline recovery tests.
5. After remote inspection allowance is available again, inventory local Git checkouts correctly on both machines; preserve dirty work and align local branches only after exact commit comparison.

This checkpoint records evidence and blockers; it does not mark SyntraKey production-ready, rollback-resistant, FIDO-certified, SOC 2 compliant, or merged into `main`.


## Development checkpoint — 2026-12-29: Guardian SyntraKey PR ancestry reconciliation

- Guardian `main` remained at `b418b3db1413ec98304f930e9ea97b2f5a5d1756`. Post-merge PR #163 workflows completed successfully, including Guardian CI (stable + Rust 1.88 MSRV), Third-party License Policy, and CodeQL Rust + Actions.
- GitHub PR readback expanded the SyntraKey ancestry from the most recent #154–#162 tail to the older foundation/store/service/host-provisioning work. The principal chain begins at #119 on `architecture/syntrakey-foundation-b0-amendment`, proceeds through #123–#129, #127, and #132–#150, then reaches the provider/conformance tail #153–#162. Several sibling branches exist; see `docs/SYNTRAKEY_DEVELOPMENT_STATUS.md` for the full parent graph.
- Child PR base snapshots #149, #150, #151, and #153 were found not to match their named parent PRs' currently reported heads. PR #151 is also reported non-mergeable. These branches require patch comparison and dependency-ordered rebasing; no automatic merge or close is safe.
- The latest provider/acceptance tail is internally aligned from #154 through #162, but its ancestors are not reconciled to current `main` after #160 and #163. PR #117 dashboard remains a separate draft based on the prior main snapshot.
- SyntraLang PR #60's graph diagnostic-memory finding is fixed at head `a2ae8d56601568d8d80f256e082f06b7d15d9f06`. The exact-head push workflow `52446873826` passed stable and Rust 1.95.0 format/check/test/Clippy. PR #60 remains draft and unmerged pending PR-level review/supply-chain gates and the PR #59 profile-boundary decision.
- No Remote Desktop Commander calls were used for this reconciliation. Local checkout presence/dirty state/branch heads remain **UNVERIFIED** until the corrected read-only inventory can be run after the quota reset. No local Git fetch/rebase/checkout or bulk PR close was performed.


## Provider candidate gate checkpoint — 2026-12-29

- `webauthn_rp 0.3.0` isolated API evaluation #150 passed its Rust 1.88/stable compile/test/Clippy workflow. Its evaluation README records advisories for `crypto-bigint 0.5.5`, `curve25519-dalek 4.1.4`, and `rsa 0.9.10`; the #150 candidate workflow does not run `cargo audit` on its own lockfile. Repeat an exact-lock audit before any provider decision.
- The #150 RP-service stable job fails at license enforcement because the parent RP-service graph still contains `webauthn-rs 0.6.3` MPL-2.0 packages. This must not be misattributed to the isolated `webauthn_rp` probe.
- `structured-webauthn 0.1.1` candidate workflows #154/#157 passed their recorded Rust 1.99/stable audit, license, build/test, Clippy, and CodeQL checks. It declares Rust 1.99, Apache-2.0 with upstream NOTICE, is pre-1.0, and adds ML-DSA algorithms requiring explicit policy review. It remains isolated/evaluation-only and is not selected for RP-service production.
- `webauthn-rs 0.6.3` remains rejected by the project RP-service MPL-2.0 policy. No license allowance was changed. Provider selection remains BLOCKED pending a candidate satisfying security advisories, license policy, the service MSRV, and complete physical/conformance acceptance.


## Development checkpoint — 2026-12-29: external rollback-anchor protocol design

- Guardian `main` at checkpoint start: `2922ff480bd05eaf6609685e2da5da16223b4154`; this includes merged documentation PRs #160, #163, and #164.
- Added `docs/SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md` on branch `docs/syntrakey-rollback-anchor-protocol-20261229` (initial content commit `f7caaeffa41cbc84308ebb8fc593b97d27c78eb9`).
- The design uses an independently persisted active checkpoint plus one pending transition. The anchor durably records a candidate before SQLite commits the corresponding security mutation; only after exact local verification does the anchor advance and the store finalize. This closes the rollback window left by updating the anchor only after a local commit.
- Startup reconciliation distinguishes committed, pending, stale, ahead, missing, unavailable, and mismatched states. No automatic abort of an unmatched pending intent is allowed; pre-commit crash and restored-old-database states are indistinguishable and fail closed.
- The spec requires exact store/anchor identity, generation, evidence sequence/digest, and schema-version binding; non-mutating inspection before migration; complete evidence coverage; durable compare-and-prepare/commit semantics; readback; idempotency; and a full crash/backup/restore fault-injection matrix.
- A bare TPM monotonic counter is explicitly insufficient. No TPM2 or other backend is selected, and no hardware capability has been verified. The Debian 13 host's `/dev/tpm0` presence is not a suitability result.
- This is a documentation/design slice only. PR #162 remains open/draft and license-blocked; no anchor implementation, authorization path, grant issuance, or side-effect dispatch was enabled.

## Development checkpoint — 2026-12-29: exact-lock RustSec audit rejects webauthn_rp candidate

- Guardian `main` at checkpoint start: `8de3a3463a154375ebe2d8ad80081fbd29212e24` (PR #165 external rollback-anchor protocol design merge). PR #165 post-merge Guardian CI, third-party license policy, and CodeQL Rust/Actions passed.
- Candidate: `webauthn_rp 0.3.0` isolated evaluation in PR #150. On candidate audit run head `f3bb7b8b6ff17ece839f34ba90631594d89e6bba`, Rust 1.88/stable formatting, check, tests, and strict Clippy passed before the security audit step.
- Added pinned `cargo-audit 0.22.2` to the isolated candidate workflow. Run `52453826353` generated candidate lock SHA-256 `adea1db2f84f0891cac1c90a7fe4d65e00727a2c8d5fb5689b3920d5709748ce`, scanned 115 dependencies, and **FAILED** with three advisories:
  - `crypto-bigint 0.5.5` — RUSTSEC-2026-0387; reverse path through `elliptic-curve 0.13.8` and `p256 0.13.2` / `p384 0.13.1`; audit fixed-version floor >=0.7.6.
  - `curve25519-dalek 4.1.4` — RUSTSEC-2026-0620; reverse path through `ed25519-dalek 2.2.0`; audit fixed-version floor >=5.1.0.
  - `rsa 0.9.10` — RUSTSEC-2023-0071, medium severity; direct dependency of `webauthn_rp 0.3.0`; audit fixed-version floor >=0.10.0.
- The exact generated Cargo.lock was preserved as artifact #18115019765 (ZIP SHA-256 `2fb1df01513076aee96616aba2113d04dcb5aad1faf3eefebb9e22cbb95e5d31`). A reverse-dependency walk of that exact archived lockfile established the paths above.
- **Provider decision: BLOCKED / NOT APPROVED as currently resolved.** No advisories were suppressed or allowlisted. A later PR #150 branch edit adds inverse `cargo tree` output, but no fresh Actions run has validated that newer step; the reverse-path analysis recorded here came from the archived lockfile itself. PR #150 remains stale against its prerequisite base and is not mergeable.
- PR #162 remains open/draft; its RP-service stable lane inherits the MPL-2.0 `webauthn-rs` dependency blocker. No license policy was changed and no SyntraKey implementation was merged by this provider audit.

## Development checkpoint — 2026-12-29: structured-webauthn exact-lock evidence and adapter algorithm review

- Guardian `main` at checkpoint start: `b6ec7313e3effcb08d43129a527b2e7120854525`; PR #166 exact-head stable CI, Rust 1.88 MSRV, third-party license policy, and CodeQL Rust/Actions all passed; its post-merge push checks also completed successfully.
- PR #154 `structured-webauthn 0.1.1` stable evaluation run `52207375695` generated lock SHA-256 `dba1a5efd83378e3494a1063e9d428a2da524a5359d4e6451fcba130c879d7a3` (105 dependencies). Exact-lock cargo-audit 0.22.2, SPDX license policy, license-text evidence, format/check/test/Clippy passed; Rust 1.99 format/check/test/Clippy passed.
- PR #157 adapter evaluation run `52213697628` generated stable lock SHA-256 `c19edafbbb8191a41f5fffdb8a0184ad5f9d4f75a7e398a315530d252cf3d5eb` (121 dependencies). Exact-lock cargo-audit 0.22.2, SPDX policy, license evidence, format/check/test/Clippy and CodeQL passed; Rust 1.99 format/check/test/Clippy passed.
- The `pin-project-lite 0.2.17` yanked warning seen in the PR #157 log occurred while Cargo installed the `cargo-audit` tool, before the candidate audit step. The archived PR #157 candidate lockfile contains `pin-project-lite 0.2.19`; this is not a structured candidate dependency finding.
- Focused source review confirms `CANDIDATE_ALGORITHMS` explicitly removes ML-DSA-44/65/87, EdDSA, ES384, and RS256. The registration options test asserts one algorithm only, ES256 (`alg=-7`); credential-envelope decode rejects any stored public key not represented as P-256.
- This is positive evaluation evidence, not production acceptance. Remaining gates: Rust 1.99 service-only MSRV decision (Guardian core remains 1.88), pre-1.0 upstream API stability review, preserve Apache-2.0 and upstream NOTICE, full signed registration/authentication parity, negative unsupported-algorithm fixtures, UV/counter/BE/BS semantics, provider-neutral conformance, and physical Firefox/Chrome authenticator acceptance using this backend. The unauthenticated `SWA1` envelope remains evaluation-only and is not a durable store/IPC format.
- `webauthn_rp 0.3.0` remains NOT APPROVED as currently resolved due the exact-lock RustSec failure recorded in PR #166. `webauthn-rs 0.6.3` remains blocked by the existing MPL-2.0 RP-service license gate. No provider was selected and no policy was relaxed.

## Development checkpoint — 2026-12-29: structured provider signed-ceremony fixture verification

- PR #157 exact head `171188ccbbe225e9ced2cfece075c3bf47777f16` adds isolated end-to-end provider tests using the public W3C WebAuthn Level 3 ES256 `fmt=none` registration vector. The known private test key is confined to `#[cfg(test)]`.
- Tests verify registration parsing/acceptance against fresh ceremony state, then a signed ES256 assertion bound to the fresh challenge, configured RP ID/origin, UP+UV, BE/BS flags, and signature counter. Replayed counter reuse is rejected.
- Negative tests reject unsupported registration COSE algorithm `-8`, wrong origin, corrupt assertion signature, missing UV, and wrong challenge.
- Candidate provider run `52460856559` passed stable and Rust 1.99 format/check/test/Clippy; exact-lock cargo-audit 0.22.2, SPDX, and license evidence passed on a 122-dependency lock (SHA-256 `dbb5d20a84494c0914ed75d0c94b41a827c53f044308dca23625834239f2cbea`).
- Guardian CI run `52460856553` passed stable and Rust 1.88; license policy run `52460856570` and CodeQL Rust/Actions run `52460856576` passed.
- **Status: VERIFIED AS AN ISOLATED PROVIDER EVALUATION, NOT PRODUCTION ACCEPTANCE.** PR #157 remains draft/unmerged and based on a stale parent. Physical Firefox/Chrome acceptance with this provider, production RP-service integration, complete provider-neutral conformance, a service-only Rust 1.99 MSRV decision, and independent review remain outstanding. Do not use the test key outside tests or the unauthenticated `SWA1` envelope as durable state/IPC.

## Follow-up clarification — structured adapter ceremony fixtures now verified

The preceding structured-provider source-review checkpoint listed full signed registration/authentication parity, negative algorithm fixtures, and UV/counter/BE/BS semantics as outstanding at that time. That gate was subsequently advanced by PR #157 head `171188ccbbe225e9ced2cfece075c3bf47777f16`: the W3C ES256 `fmt=none` registration and signed assertion fixtures now pass, along with unsupported algorithm, wrong origin, corrupt signature, missing UV, wrong challenge, and counter-reuse rejection. Physical Firefox/Chrome authenticator acceptance using this candidate and production RP-service integration remain open.

## Development checkpoint — 2026-12-29: packed ES256 self-attestation fixture verified

- PR #157 exact head `10edae61ac760afb8433c2184c137c8b3728b9ae` adds a deterministic packed self-attestation registration fixture alongside W3C `fmt=none` and signed ES256 authentication tests. The fixed P-256 key material is test-only under `#[cfg(test)]`.
- The packed fixture constructs authenticator data with UP+UV+AT, the W3C test AAGUID/credential ID and matching P-256 COSE key, then signs `authenticatorData || SHA256(clientDataJSON)` into CBOR `fmt=packed`, `alg=-7`.
- The packed-registration fixture passes along with the signed assertion suite and negative cases for unsupported EdDSA registration algorithm, wrong origin, corrupt signature, missing UV, wrong challenge, and signature-counter reuse.
- Provider run `52463773349` passed stable and Rust 1.99 format/check/tests/Clippy, plus exact-lock cargo-audit 0.22.2, SPDX, and license evidence. Candidate lock: 122 dependencies, SHA-256 `dbb5d20a84494c0914ed75d0c94b41a827c53f044308dca23625834239f2cbea`; artifact #18121365494 (ZIP digest `cb0afdbd31a1d6e020ee2927febe0ea1515bf2d1b3047e7e36097d97ef11d94d`). `pin-project-lite` resolves to 0.2.19.
- Guardian CI run `52463773321` passed stable and Rust 1.88; license policy `52463773269` and CodeQL Rust/Actions `52463773347` passed.
- **Status: VERIFIED AS AN ISOLATED PROVIDER EVALUATION, NOT PRODUCTION ACCEPTANCE.** PR #157 remains draft/unmerged and based on a stale parent. Physical Firefox/Chrome acceptance using this provider, production RP-service integration, complete provider-neutral conformance, a service-only Rust 1.99 MSRV decision, upstream NOTICE preservation, and independent review remain outstanding.

## Development checkpoint — 2026-12-29: RP-ID-hash and User Presence negative tests verified

- PR #157 exact head `f509248a645699ea79988fed352b2a9132899342` adds two more WebAuthn authentication negatives: a correctly signed assertion whose authenticatorData RP-ID hash is for `attacker.example` while client origin remains `https://example.org` is rejected; and a correctly signed assertion with UV set but User Presence absent is rejected.
- The full structured candidate suite now covers W3C `fmt=none` and packed ES256 self-attestation registration, signed ES256 authentication, UP+UV, BE/BS, origin/challenge binding, RP-ID hash validation, unsupported algorithm rejection, corrupted signatures, and signature-counter rollback/reuse.
- Candidate provider workflow `52466006062` passed stable and Rust 1.99 format/check/tests/Clippy, exact-lock cargo-audit 0.22.2 and SPDX/license evidence. The stable candidate lock remains 122 dependencies, SHA-256 `dbb5d20a84494c0914ed75d0c94b41a827c53f044308dca23625834239f2cbea`; artifact #18122286788.
- Guardian CI run `52466006039` passed stable and Rust 1.88; license policy `52466006052` and CodeQL Rust/Actions `52466006037` passed.
- **Status: VERIFIED AS AN ISOLATED PROVIDER EVALUATION, NOT PRODUCTION ACCEPTANCE.** PR #157 remains draft/unmerged on a stale parent. Physical Firefox/Chrome acceptance using this provider, production RP-service integration, complete provider-neutral conformance, a service-only Rust 1.99 MSRV decision, upstream NOTICE preservation, and independent review remain outstanding.


## Development checkpoint — 2026-12-30: Syntra OS test-host TPM 1.2 verified; generation-aware inventory slice

- Reconciled Guardian `main` at exact base `4885255fc1e09a3ead3649a69d20b336f8c82710`. The read-only rollback-anchor inventory helper from PR #171 is already merged and has a mocked TPM 2.0 CI path.
- Read-only output received from the separate Debian 13 Syntra OS test host (`syntra`): kernel `6.12.117+deb13-amd64`; sysfs `tpm_version_major=1`; kernel log identifies `tpm_tis 00:05: 1.2 TPM (device-id 0x0, rev-id 78)`; `/dev/tpm0` is a character device, mode `660`, owner `tss`, group `root`. The output reports `tpm2-tools` and `dmidecode` absent. **TPM 1.2 generation is verified for this test host.**
- TPM manufacturer/firmware, TrouSerS/tpm-tools availability, NV attributes/capacity, counter support, reset behavior, physical-presence requirements, and power-fail durability remain **UNVERIFIED**. The active Debian 13 fanless development host (`gd2bk1ng-Alice-Key`) still needs a separate inventory; do not conflate the two machines.
- Debian 13's supported `trousers` package is the legacy TSS daemon implementation for TSS 1.1b/1.2; `tpm-tools` supplies TPM management utilities. The latter includes state-changing commands, so the current discovery step reports package/tool availability only and does not execute TPM 1.2 commands, start `tcsd`, or provision hardware. No package was installed and no TPM write was performed during this checkpoint.
- Follow-up implementation slice on branch `feat/syntrakey-tpm12-inventory-20261230`: make the existing helper generation-aware. TPM 1.2 reports package and executable presence only; TPM 2.0 retains bounded read-only `tpm2_getcap` property queries; unknown or multiple TPM sysfs entries cause generation-specific probing to be skipped. Extend deterministic shell tests for both major paths and assert that TPM 1.2 tool stubs are never executed.
- Security boundary unchanged: TPM generation or a monotonic counter alone is not rollback-anchor suitability. No backend is selected, no TPM 1.2 counter is created or incremented, and no anchor implementation, authorization, grant issuance, or side-effect dispatch is enabled.
- Source evidence: Debian Trixie package metadata for [`trousers`](https://packages.debian.org/trixie/amd64/trousers) and [`tpm-tools`](https://packages.debian.org/trixie/amd64/tpm-tools). The hardware observation itself came from the user-provided local terminal output, not a remote device inspection.
- Validation status at checkpoint creation: hardware generation **VERIFIED** for the separate test host; generation-aware helper changes **IN PROGRESS**; hosted exact-head CI **PENDING**; TPM rollback-anchor suitability **UNVERIFIED**.


## Development checkpoint — 2026-12-30: PR #173 merged; TPM 1.2 read-only discovery refinement

- PR #173 (`feat(syntrakey): add TPM 1.2-aware rollback-anchor inventory`) was merged by rebase into protected Guardian `main` at `c3dbc811a948e958acc61e7198e7b523f8f7dafc`. Its exact head was `bd40e716c2884cc75d92fdea91a2c847e50a0412`, based directly on prior `main` `4885255fc1e09a3ead3649a69d20b336f8c82710`.
- Exact-head validation: Guardian CI stable + Rust 1.88 format/check/test/strict Clippy passed; Third-party License Policy passed; CodeQL Rust and Actions passed. The repository allowed only rebase merge (squash and merge-commit methods were rejected), so no repository settings were changed.
- PR #173 made the existing read-only inventory helper generation-aware: TPM 1.2 reports legacy `trousers`/`tpm-tools` and executable availability without invoking TPM 1.2 commands; TPM 2.0 retains bounded read-only `tpm2_getcap` property queries; unknown/multiple TPM generations skip generation-specific queries. Its mock test asserts TPM 1.2 command stubs were not run.
- Follow-up branch `feat/syntrakey-tpm12-readonly-probe-20261230` adds two documented read-only TPM 1.2 calls when installed and `timeout` exists: `tpm_version` reports TPM version/manufacturer; `tpm_nvinfo --list-only` lists defined NV index identifiers without reading NV contents. Each call is bounded by five seconds. The helper never starts `tcsd`, changes ownership, provisions or defines counters, reads NV contents, or performs NV writes/clear/release.
- Debian Trixie manpages document [`tpm_version(1)`](https://manpages.debian.org/trixie/tpm-tools/tpm_version.1.en.html) as reporting TPM version/manufacturer and [`tpm_nvinfo(8)`](https://manpages.debian.org/trixie/tpm-tools/tpm_nvinfo.8.en.html) as supporting `--list-only` for NV area index identifiers. These are diagnostics only; their output does not prove monotonic-counter or anchor suitability.
- Validation status for follow-up at checkpoint creation: source/docs/test edits **IN PROGRESS**; hosted exact-head CI **PENDING**; TPM 1.2 hardware counter support and complete rollback-anchor suitability **UNVERIFIED**. No package was installed and no hardware write was performed.


## Development checkpoint — 2026-12-30: PR #174 merged; bounded TPM 1.2 read-only probes

- Guardian `main` before merge was `c3dbc811a948e958acc61e7198e7b523f8f7dafc`. PR #174 (`feat(syntrakey): add bounded read-only TPM 1.2 discovery`) targeted that exact base and exact head `2c572bae8fda25b514f0e6d27395a9285b404e14`; it was merged by rebase into protected `main` at `7b5ab216ab6bc0fef668be718b59e39e0503c741`.
- Exact-head validation: six checks passed — stable Format/Check/Test/strict Clippy; Rust 1.88 MSRV; Third-party License Policy; CodeQL Rust; CodeQL Actions; and GitHub Advanced Security code scanning reported no new alerts in the changed code.
- The TPM 1.2 helper runs only `tpm_version` (version/manufacturer) and `tpm_nvinfo --list-only` (NV index identifiers only) when the executables and `timeout` are already available. Each command is bounded to five seconds. It does not read NV contents, start or enable `tcsd`, install packages, change ownership, define/release NV indices, create/increment counters, clear the TPM, or provision hardware.
- The deterministic TPM 1.2 test asserts the only invoked tools are exactly `tpm_version` and `tpm_nvinfo --list-only`; stubs for `tcsd`, TPM 2.0 capability calls, NV read/write/define/release, TPM clear, and ownership changes remain uninvoked. Exact-head Guardian CI and license/CodeQL workflows passed.
- Post-merge push workflows observed immediately after merge: Guardian CI run `52651454204` was queued; Third-party License Policy run `52651454219` was in progress; CodeQL run `52651454171` was queued. Their final post-merge outcomes were **PENDING** at this checkpoint.
- Hardware state is unchanged. The separate Syntra OS test host's TPM 1.2 generation is verified from user-provided sysfs/kernel output; manufacturer/firmware, TrouSerS/tpm-tools presence on that host, NV layout/attributes, hardware counter capability, reset behavior, and power-fail durability remain **UNVERIFIED**. The active Debian 13 fanless development host's TPM inventory remains **UNVERIFIED**.
- No TPM command was run against either physical host by this development step, no packages were installed, and no TPM state was changed. No local Guardian checkout synchronization is claimed.
- Next: run the merged helper read-only on the Syntra OS test host, then separately on the active development host. Inspect counter-capability properties through a read-only TSS API only after confirming available packages, daemon state, and API support. A monotonic counter alone does not establish atomic rollback-anchor suitability; the independent pending/commit/readback/recovery contract remains design-only.


## Hardware inventory checkpoint — 2026-12-30: Syntra OS TPM 1.2 tooling absence verified

- Host: separate Debian GNU/Linux 13 (trixie) Syntra OS test machine, hostname `syntra`; kernel `6.12.117+deb13-amd64 x86_64`.
- The user ran the merged Guardian helper pinned to `7b5ab216ab6bc0fef668be718b59e39e0503c741`. The helper completed in read-only mode.
- Hardware observations: `/dev/tpm0` exists as a character device, mode `660`, owner `tss`, group `root`; sysfs reports exactly one TPM entry, `tpm_version_major=1`, with minor version unavailable. TPM 1.2 generation is **VERIFIED** for this host.
- Software observations: Debian package query reports `trousers=not-installed` and `tpm-tools=not-installed`; `tcsd`, `tpm_version`, and `tpm_nvinfo` executables are unavailable. The helper correctly skipped both TPM 1.2 queries. This is positive evidence of missing software, not an error or failed hardware test.
- Manufacturer/firmware, NV index inventory and attributes, monotonic-counter availability/capacity, counter increment interval, reset/power-cycle behavior, physical-presence requirements, and power-fail durability remain **UNVERIFIED**. No TPM capability query was made.
- No packages were installed, no daemon was started, and no TPM hardware state was changed during this inventory.
- Technical research: the TCG TSS 1.2 specification defines read-only capability properties for available counters, maximum counter count, active counter ID, and minimum increment interval. Debian Trixie provides `libtspi-dev`/TrouSerS and `tpm-tools`; however `tpm-tools` depends on the TrouSerS daemon package, whose package file list includes `tcsd.service`. Any future package installation and temporary daemon activation must be a separately controlled, explicit step. Do not use direct raw TPM access to bypass the TSS service boundary.
- Next: source-verify the exact Debian TrouSerS 1.2 API/constants and test a bounded, read-only `Tspi_TPM_GetCapability` probe with mocks. Then, only after a controlled service-lifecycle plan is established, consider a host-side read-only query. Do not create, increment, read, write, define, or release any TPM counter/NV data.


## Development checkpoint — 2026-12-30: PR #176 merged; TPM 1.2 TSS ABI and runtime isolation verified

- Guardian \`main\` base at start: \`275b41ca8084733043685389c22ce387e9c68c75\`. PR #176 merged by rebase at \`71b247aa6762588d8a6a12f42b2a3759ee50ad89\` after exact-head stable formatting/check/test/strict Clippy, Rust 1.88 MSRV, Third-party License Policy, CodeQL C/C++, CodeQL Actions, and CodeQL Rust all passed. Post-merge Third-party License Policy passed; post-merge Guardian CI and CodeQL were running when recorded.
- Probe ABI correction: TrouSerS \`Tspi_TPM_GetCapability\` receives the sub-capability as a native TSS \`UINT32\` memory buffer and normalizes a four-byte TPM property response to host byte order before returning. The probe passes an aligned native \`UINT32\` and copies the returned value with \`memcpy\`. The deterministic mock models the TSP API boundary and uses asymmetric fixtures; it does not model raw TPM wire bytes.
- The probe issues only four \`TSS_TPMCAP_PROPERTY\` requests: \`COUNTERS\` (\`0x24\`), \`MAXCOUNTERS\` (\`0x25\`), \`ACTIVECOUNTER\` (\`0x26\`), and \`MIN_COUNTER\` (\`0x27\`). It does not create/increment counters or access NV data. This is capability discovery only, not a rollback-anchor implementation.
- Source-level daemon review found that \`tcsd\` startup performs additional work before accepting clients: opens the TPM device; calls startup capability discovery for TPM version, supported command ordinals and property information; initializes authorization/event-log structures; and on TPM 1.2 performs read-only key-handle/key-status capability discovery for owner-evict handling. It initializes a system-persistent-store cache on disk. The controlled run must therefore use a temporary \`system_ps_file\` path. No counter creation/increment or NV define/read/write/release operation was identified in the reviewed startup path. Exact Debian Trixie package contents and runtime dependencies still need local staging/inspection before hardware execution.
- Syntra OS user-reported preflight: Debian 13 Trixie test host \`syntra\`, architecture \`amd64\`, compiler \`/usr/bin/cc\`; \`tss\` account UID 102/group GID 104; \`/dev/tpm0\` character device owned by \`tss\`, mode \`0660\`; no \`tcsd\` process, \`tcsd.service\`/\`trousers.service\`, or port-30003 listener. Unprivileged \`unshare --net\` is denied, while \`sudo unshare --net -- true\` and \`sudo runuser -u tss -- id\` succeed.
- Planned runtime staging (not yet performed): use \`apt-get download\` for the exact Debian packages and \`dpkg-deb -x\` into a temporary tree; do not run package installation or maintainer scripts. Then inspect package metadata, file list, ELF dependencies, config requirements, and TSS client library resolution. Only after that review should an isolated foreground \`tcsd\` run as \`tss\` in a private network namespace with loopback only, \`remote_ops\` unset, a \`tss:tss\` mode-0600 temporary config, a \`tss:tss\` mode-0700 temporary persistent-store directory, bounded probe, and cleanup be attempted.
- At this checkpoint no packages were installed or extracted, no daemon was started, no physical TPM query was made, and no TPM state was changed. Manufacturer/firmware, NV attributes/capacity, monotonic-counter availability, reset behavior, physical-presence requirements, and power-fail durability remain UNVERIFIED. The active Debian 13 fanless development host requires its own independent inventory.

## Development checkpoint — 2026-12-30: Debian Trixie TrouSerS package and runtime inspection

- Guardian `main` baseline: `34f647f26eb27f3c53ef47f5d6fe965d7ed0303a` (PR #177 merged). Post-merge Guardian CI, CodeQL, and Third-party License Policy all completed successfully.
- On the separate `syntra` Debian 13 test host, the exact Debian TrouSerS/TSS packages were downloaded with `apt-get download` and extracted with `dpkg-deb -x` only. No package installation or maintainer script was run. Extracted `tcsd` ELF dependencies resolve against host libraries; the merged TPM 1.2 probe compiled against the extracted TSS headers and `libtspi`, and its `--help` path passed.
- The package's systemd `tcsd.service` is `Type=forking` with `ExecStart=/usr/sbin/tcsd` and no explicit `User=`; the SysV script declares `USER=tss`. The package `postinst` sets `/etc/tcsd.conf` to owner/group `root:tss` and mode `0640`, enables the SysV/systemd service, and attempts to start it. These scripts were displayed but never executed.
- Important Debian configuration correction: the extracted default config remains owned by the extracting user and mode `0644` because `postinst` did not run. Debian's patched TrouSerS contract expects `root:tss 0640`; this is readable by `tss` via its group and not writable by the daemon account. Do not use the historical upstream `tss:tss 0600` rule for this Debian package. Generate a separate temporary root-owned config with only the temporary `system_ps_file` override; leave `remote_ops` unset (default deny).
- The temporary system persistent-store directory must be `tss:tss 0700`, with `system_ps_file` kept under that directory rather than the default `/var/lib/tpm/system.data`. Run the extracted daemon directly in foreground mode as `tss` inside a private network namespace with loopback only; do not install or invoke the packaged service. Bound execution, terminate the daemon, and clean the runtime directory.
- **Current physical-test status:** no package is installed, no daemon has started, no TPM capability query has been performed, and no TPM state has changed. The daemon's reviewed startup path performs additional read-only capability discovery (including TPM version/ordinal/property and TPM 1.2 key-handle/status discovery); the four-property probe itself remains limited to monotonic-counter capability properties. No counter/NV mutation is in scope.
- Next: perform only the bounded isolated `tcsd` + read-only capability-probe run after confirming the runtime directory/config setup. Record the four returned property values as diagnostic evidence only, not proof of atomicity, durability, reset resistance, or rollback-anchor suitability. The active fanless development host remains a separate, uninventoried machine.

## Hardware capability checkpoint — 2026-12-30: Syntra OS TPM 1.2 read-only counter properties

- Host: separate Debian GNU/Linux 13 Trixie Syntra OS test machine, hostname `syntra`; kernel `6.12.117+deb13-amd64 x86_64`; sysfs TPM major version `1`; `/dev/tpm0` owned by `tss`, mode `0660`.
- Debian TrouSerS/TSS packages were downloaded and extracted only. No packages were installed and no package maintainer scripts ran. The extracted `tcsd` dependencies resolved; the merged `syntrakey-tpm12-capability-probe.c` compiled against extracted TSS headers/library and its `--help` path passed.
- Runtime: a generated Debian-compliant temporary config (`root:tss 0640`) pointed `system_ps_file` to a temporary `tss:tss 0700` store; `remote_ops` was left unset. Extracted `tcsd` ran as unprivileged `tss` inside a private network namespace with loopback only. The daemon reported `TCSD ... up and running`; the probe returned exit status 0; shutdown output reported `Isolated daemon stopped.`
- Physical read-only result: `available_counters=3`; `maximum_counters=4`; `active_counter_id=54285744` (`0x033C55B0`); `minimum_increment_interval_tenths_seconds=0`. Per the TCG TSS 1.2 specification, the active-counter result is a `TPM_COUNT_ID`, not the counter value; `0xffffffff` represents no active counter. The active ID's origin/owner is unknown; do not use, increment, or release it. The 3/4 availability observation is a property snapshot and may vary.
- The daemon logged `TCSD TDDL ioctl: (25) Inappropriate ioctl for device`, followed by `Falling back to Read/Write device support` and `TCSD ... up and running`. This is the documented TDDL fallback, not startup failure; a Debian bug report records the same message sequence followed by successful startup.
- Scope: the probe invokes only `Tspi_TPM_GetCapability` for the four read-only properties. `tcsd` startup also performs read-only TPM capability discovery as previously reviewed. No counter create/increment, NV define/read/write/release, TPM clear, or ownership change was performed. No package was installed and no persistent system service was enabled.
- **Status:** four TPM 1.2 monotonic-counter capability properties **VERIFIED** on the separate test host. Hardware backend suitability remains **UNVERIFIED**: no counter lifecycle/authentication test, atomic compare-and-advance design, reset/replacement resistance, power-loss durability, or recovery protocol has been validated. The active fanless development host remains a separate, uninventoried machine.
- Authoritative references: [TCG TSS 1.2 specification](https://trustedcomputinggroup.org/wp-content/uploads/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf); [TCG TPM 1.2 Part 1 counter design](https://medias.cdn.trustedcomputinggroup.org/production/mainP1DPrev103_83f88abe9a.pdf); [Debian bug #739485 with the TDDL fallback log](https://bugs.debian.org/cgi-bin/bugreport.cgi?bug=739485). The capability values themselves are user-provided physical test output.


## Development checkpoint — 2026-12-30: TPM 1.2 monotonic-counter semantics and anchor suitability gate

- Guardian `main` at checkpoint: PR #179 merged by rebase at `f7475d97deb6c4017b826cbe1516a3f3afb91ca6`. Post-merge Guardian CI, CodeQL, and Third-party License Policy completed successfully.
- The separate Debian 13 Syntra OS test host's physical read-only TPM 1.2 capability query remains verified: three available counters, maximum four, active counter ID `0x033C55B0`, minimum increment interval zero tenths of a second, probe exit status 0. No package was installed; the temporary `tcsd` ran as `tss` in a loopback-only private network namespace and stopped after the query. No counter or NV mutation occurred.
- Standards review: TCG TPM 1.2 Main Part 1 Section 17 requires at least four concurrent counters, non-reuse of previous counter values, and one selected counter handle per successful `TPM_Startup(ST_CLEAR)` interval: the first successful increment selects the handle and later increments of other handles fail; counter creation does not select it. Main Part 2 `TPM_STCLEAR_DATA.countID` resets to NULL at `TPM_Startup(ST_CLEAR)`. The non-sentinel active ID reported by this test is therefore a currently selected identifier; its provenance and authorization owner are unknown. Do not modify it.
- The TSS 1.2 TSP counter API exposes `Tspi_TPM_ReadCurrentCounter`; it does not expose ordinary TSP create/increment functions. The counter value structure has a four-byte label and a 32-bit value. A counter alone cannot store/atomically compare SyntraKey's full checkpoint tuple or pending transaction. **Counter-only backend rejected; a compound single-writer coordinator plus independently proven authenticated/durable checkpoint record remains an unselected research candidate.**
- Detailed review and references: [TPM 1.2 Monotonic-Counter Evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md). The active fanless development host remains a separate, uninventoried machine.
- User reports APT listing `dmidecode 3.6-2` as the newest version, while `dmidecode --version` returned command-not-found. Exact dpkg status/binary path and read-only SMBIOS Type 43 output are pending; do not infer a TPM vendor/firmware from the package result.
- Next implementation slice: build the deterministic in-memory anchor state machine and protocol-boundary fault-injection tests, without hardware mutation. In parallel, complete the two-host inventory distinction and read-only TSS API/header inspection before considering any compound hardware backend.

## Development checkpoint — 2026-12-30: TPM 1.2 host identity and rollback-anchor model merge

- Guardian `main` after merge: `55aea5a271897b0a846e2fc36edb3d7e8c943490`. PR #181 merged by rebase from exact head `a7d94ddab9f5359832f823cd4d3a76b0eb6e62ec`.
- PR #181 exact-head workflows all completed successfully: SyntraKey Rollback Anchor Model (stable and Rust 1.88), Guardian CI, CodeQL, and Third-party License Policy. The in-memory model is dependency-free, forbids unsafe Rust, and exercises checkpoint prepare/commit/reconciliation invariants and concurrent prepare. It is a reference/test model only: no filesystem, SQLite, network, cryptography, TPM, or hardware I/O; no claim of durable writes or production rollback protection.
- The separate Debian 13 Trixie Syntra OS test host `syntra` is a Lenovo ThinkPad T440p, machine type 20AN0069US, Intel Core i5-4200M, with one 4 GB DDR3-1600 SODIMM installed, a vacant second slot, and a reported 16 GB SMBIOS maximum. BIOS is Lenovo GLETA1WW (2.55), dated 2020-04-20.
- Complete user-provided SMBIOS 2.7 output contained no standard Type 43 TPM Device structure. It contained Lenovo OEM Type 134, handle `0x0030`, bytes `86 10 30 00 00 53 54 4D 20 01 01 00 00 03 01 02`, and strings `TPM INFO` / `System Reserved`. OpenDMI's reverse-engineered layout places the four-byte TCG vendor ID at offset `0x05`; `STM ` identifies STMicroelectronics. This does not identify exact TPM silicon model/revision or TPM firmware. BIOS `Firmware Revision 1.12` is not TPM firmware. Unique serials and UUIDs are intentionally excluded.
- The staged Debian TrouSerS packages remained extracted-only and not installed. A recursive search of extracted `usr/include/tss` returned no matches for `Tspi_TPM_ReadCurrentCounter`, `Tspi_TPM_CreateCounter`, `Tspi_TPM_IncrementCounter`, `TPM_CreateCounter`, or `TPM_IncrementCounter`. This is a header-text result only; shared-library exported symbols and lower-level command reachability remain unverified. The inspection made no TPM connection or mutation.
- The physical read-only TPM 1.2 capability snapshot remains `available_counters=3`, `maximum_counters=4`, `active_counter_id=0x033C55B0`, minimum interval `0` tenths of a second. Its provenance and authorization owner remain unknown. Do not use, increment, or release it. No counter/NV/ownership mutation occurred.
- Next: inspect staged library exports read-only if the temporary package tree remains; independently inventory the active fanless Debian 13 development host; keep hardware mutation disabled pending separately reviewed authorization and recovery proof.

## Development checkpoint — 2026-12-30: TCS monotonic-counter interface confirmed

- Follow-up read-only inspection corrected the first, incomplete TSS header search. The staged Debian `usr/include/tss/tspi.h:560` declares `TSPICALL Tspi_TPM_ReadCounter`; it does not declare `Tspi_TPM_ReadCurrentCounter`, `Tspi_TPM_CreateCounter`, or `Tspi_TPM_IncrementCounter`. The staged `libtspi.so` exports `Tspi_TPM_ReadCounter`.
- The staged Debian `usr/include/tss/tcs.h:903-937` declares `Tcsip_ReadCounter`, `Tcsip_CreateCounter`, `Tcsip_IncrementCounter`, `Tcsip_ReleaseCounter`, and `Tcsip_ReleaseCounterOwner`. The prior five-name scan was incomplete; it did not search for `Tspi_TPM_ReadCounter` or the `Tcsip_*` family.
- The read-only ELF scan of staged `libtspi.so` also found `RPC_*Counter` and `Transport_ReadCounter` symbols. These are implementation RPC/transport symbols and are not evidence of additional documented TSP wrapper names.
- TCG TSS 1.2 defines `Tcsip` as the TCS interface prefix for functions that call the TPM (Section 2.1) and specifies the monotonic-counter TCS function family (Section 5.8.2.14). TCS architecture provides one shared TCS per platform OS and serialized single-threaded TPM access; any service provider must be permitted to connect and obtain TCS services. Individual TCS interface operations are intended to be atomic, but that does not make a multi-call anchor/database transition atomic or give SyntraKey exclusive ownership. A system-service TCS must not transfer raw authentication data from a service provider directly to TCS (Sections 1.9.2–1.9.2.1).
- The exact Debian `tcsd` runtime exposure, build-time counter support, IPC permissions, authorization/session lifecycle, and conformance to the system-service auth-transport boundary remain **UNVERIFIED**. No TCS/TSP counter function was called; no daemon was started during this inspection; no counter/NV/ownership/key mutation occurred.
- Source/specification references: [TCG TSS 1.2 specification](https://medias.cdn.trustedcomputinggroup.org/production/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf); upstream TrouSerS implementation examples at a pinned revision: [TSP counter wrapper](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/tspi/tspi_counter.c), [TCS RPC dispatch](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/tspi/rpc/tcs_api.c), and [TCS counter request implementation](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/tcs/rpc/tcstp/rpc_counter.c). These upstream sources are not a substitute for verifying the exact Debian Trixie runtime binary/package build.

## Development checkpoint — 2026-12-30: TSS TCS interface naming and atomicity wording refined

- Specification review refined the previous TCS-interface checkpoint. TSS 1.2 Section 2.1 distinguishes `Tcsi` (TCS interface functions that do not themselves result in a TPM call) from `Tcsip` (TCS interface functions that do result in a TPM call). Sections 1.9.2.5 and 5.8.2 describe the TCS TPM Parameter Block Generator (`TcsipBG`) and its TPM-command functions; Section 5.8.2.14 specifically documents the monotonic-counter `Tcsip_*` functions.
- Thus the staged `tcs.h` declarations are TCS-level TPM-call functions, not TSP `Tspi_*` wrappers. The staged `tspi.h`/library separately confirm only the implementation-specific TSP read wrapper `Tspi_TPM_ReadCounter` from the names examined. The exact Debian `tcsd` build support, RPC exposure, caller access policy, authorization/session handling, and transport protection remain **UNVERIFIED**.
- TSS 1.2 requires one TCS per platform OS and single-threaded TPM access; any service provider must be allowed to obtain TCS services. The statement that each TCS interface operation is intended atomic appears in an informative comment, so record it as design intent rather than a normative crash-atomicity guarantee. In any event, per-operation handling is not an atomic multi-call transaction across a TPM counter and a local durable store.
- A system-service TCS must not transfer raw authentication data directly from a service provider. Any future counter adapter must use a reviewed, protected authorization/session flow, preserve shared-TCS coordination, and add its own durable transaction/reconciliation protocol. No TCS/TSP counter function was invoked and no TPM state was changed.
- References: [TCG TSS 1.2 specification, TCS architecture and naming convention](https://medias.cdn.trustedcomputinggroup.org/production/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf); see also the detailed [TPM 1.2 Monotonic-Counter Evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md).

## Development checkpoint — 2026-12-30: TCS C/IDL counter service and owner authorization review

- The TCG TSS 1.2 specification defines all five monotonic-counter `Tcsip_*` functions under Section 5.8.2.14 with both C and IDL signatures. This is a specified TCS-level TPM-call service interface, distinct from TSP `Tspi_*` wrappers; Section 2.1 distinguishes `Tcsip` (TPM-call functions) from `Tcsi` (functions that do not themselves call the TPM). Section 1.9.2.5 describes the TCS TPM Parameter Block Generator (`TcsipBG`) that converts TCS call parameters into TPM command byte streams.
- Section 5.8.2.14's informative warning says create, increment, and release counter arguments must be restricted to platform-owner-authorized use and that implementation-specific enforcement will vary by OS. Section 1.9.5 describes command filtering and the need for implementation policy. Do not interpret the existence of standard methods or C/IDL signatures as unrestricted caller authority.
- The TCS is shared across service providers and must provide single-threaded TPM access; a system-service TCS must not accept raw authentication data directly from service providers. Each TCS interface operation is only described as intended to be atomic in an informative comment; this is design intent, not a cross-call or crash-atomic transaction guarantee.
- Exact Debian Trixie `tcsd` counter dispatch/build support, local/RPC method exposure, command-filtering configuration, caller access policy, authorization/session lifecycle, and transport protection remain **UNVERIFIED**. No TSS counter method was called and no daemon was started for this inspection. The active TPM counter ID remains untouched; no TPM state changed.
- Reference: [TCG TSS 1.2, TCS architecture, naming, command filtering, and monotonic-counter C/IDL definitions](https://medias.cdn.trustedcomputinggroup.org/production/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf).

## Development checkpoint — 2026-12-30: TrouSerS remote_ops and conditional counter dispatch qualification

- Pinned upstream TrouSerS source/manpage review found the counter RPC handlers in `rpc_tcstp_tcs.h` are compiled only under `TSS_BUILD_COUNTER`; otherwise those wrapper names resolve to error stubs. The staged public `tcs.h` declarations alone do not prove the daemon binary contains working counter dispatch.
- Upstream `tcsd(8)` and `tcsd.conf(5)` describe `remote_ops` as an allowlist for commands executed by non-local hosts. It defaults to denying remote operations, but the man page states localhost connections allow any ordinals by default. The remote operation group table does not list the TPM counter operations. Therefore an unset `remote_ops` configuration is **not** local counter-caller isolation.
- The exact Debian Trixie `tcsd` build flag, local service/socket access controls, RPC exposure, command filter and authorization/session enforcement remain **UNVERIFIED**. Static inspection of the staged daemon ELF, package build metadata, and staged config/manpages should precede any runtime proposal. Do not start the daemon, invoke TCS counter functions, or mutate TPM state for this inspection.
- References: pinned upstream [counter RPC wrapper declarations](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/include/rpc_tcstp_tcs.h), [remote-operation group table](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/include/tcsd_ops.h), [tcsd(8)](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/man/man8/tcsd.8.in), and [tcsd.conf(5)](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/man/man5/tcsd.conf.5.in). These are upstream source references, not verified Debian Trixie runtime evidence.

## Development checkpoint — 2026-12-30: Debian Trixie tcsd local access semantics verified from packaged manpages

- The Debian Trixie packaged `tcsd(8)` manpage for source package `trousers 0.3.15-0.4` states that localhost connections allow any TCS ordinals by default. The packaged `tcsd.conf(5)` manual describes `remote_ops` as an allowlist for TSPs on non-local hosts, with remote access denied by default.
- Therefore, `remote_ops` unset/empty does **not** establish local application isolation. It only leaves remote TCS operations denied; local socket/port accessibility and any daemon-side policy must be assessed separately. The earlier isolated `tcsd` run was in a private network namespace, but this setting should not be represented as a local command restriction.
- Pinned upstream TrouSerS `rpc_tcstp_tcs.h` declares counter RPC wrappers only under `TSS_BUILD_COUNTER`; with the feature disabled, these wrappers map to error stubs. Exact Debian staged `tcsd` build flag and dispatch are still unverified.
- References: Debian Trixie [`tcsd(8)`](https://manpages.debian.org/trixie/trousers/tcsd.8.en.html) and [`tcsd.conf(5)`](https://manpages.debian.org/trixie/trousers/tcsd.conf.5.en.html); upstream [`rpc_tcstp_tcs.h`](https://github.com/srajiv/trousers/blob/1722374cb9dbab6053a71d9422efc3c50e912197/src/include/rpc_tcstp_tcs.h).


## Development checkpoint — 2026-12-30: Exact Debian Trixie tcsd counter-dispatch symbols verified

- Package identity: staged `trousers` and separately downloaded `trousers-dbg` are both Debian Trixie version `0.3.15-0.4`, amd64. The staged `/usr/sbin/tcsd` GNU Build ID is `60dec3db42606ec86726c707d952b274ef50ad75`.
- The extracted debug file `/usr/lib/debug/.build-id/60/dec3db42606ec86726c707d952b274ef50ad75.debug` reports the identical Build ID. Read-only `nm` and `readelf` inspection found the five RPC handler symbols `tcs_wrap_ReadCounter`, `tcs_wrap_CreateCounter`, `tcs_wrap_IncrementCounter`, `tcs_wrap_ReleaseCounter`, and `tcs_wrap_ReleaseCounterOwner`, plus their five corresponding `TCSP_*Counter_Internal` implementations. Each appears as a nonzero-sized text function in the matched symbol table.
- **Result: exact Debian Trixie `tcsd` counter-dispatch code inclusion VERIFIED.** This resolves the earlier uncertainty about whether counter handlers were compiled into this daemon binary, which mattered because pinned upstream source conditionally compiles the RPC wrappers under `TSS_BUILD_COUNTER`. The exact Debian compiler flag itself was not recovered; the matched binary symbols are direct evidence of the resulting code.
- Scope remains static only. A debug file with an identical GNU Build ID identifies the exact binary, but the symbol evidence does not establish runtime RPC reachability, active daemon state, local socket/IPC access, command filtering, owner authorization/session checks, caller isolation, or transport protection. No package was installed, no daemon was started for this inspection, no TSS counter method was called, and no TPM state was changed. Do not touch active counter ID `0x033C55B0`.
- Next: inspect matched handler/internal function disassembly or source-correlated debug information read-only to understand authorization and dispatch paths; inspect Debian service/socket permissions separately. Do not start the service or execute counter calls. Keep the active fanless development-host TPM inventory separate and unverified.

## Development checkpoint — 2026-12-30: Debian Trixie TPM counter auth-session path statically characterized

- PR #182, documentation-only TPM identity/TSS counter-dispatch evaluation, merged by rebase at `30ded4158cdeae53d226f7f7ad9792d65e3f5b06`; exact PR head was `be1874bb265812d83a0223b6d8c36337813531ca`. Guardian CI (stable and Rust 1.88), CodeQL Rust/C++/Actions, and Third-party License Policy passed on the exact head. Workflow run IDs: Guardian CI `52689444150`, CodeQL `52689444161`, Third-party License Policy `52689444124`.
- Static analysis used Debian Trixie `trousers 0.3.15-0.4` amd64 and `trousers-dbg 0.3.15-0.4`; the debug file and original stripped `tcsd` share GNU Build ID `60dec3db42606ec86726c707d952b274ef50ad75`. The persistent extracted files are on the separate `syntra` test host under `~/.cache/syntrakey-tpm12-debug/`.
- DWARF maps `auth_mgr_check` at `0xd570` to `src/tcs/tcs_auth_mgr.c:315`, and helper `TPM_LoadAuthContext` at `0xd480` to line 560. The disassembly shows `auth_mgr_check` scanning active authentication mappings and matching the TCS context handle with the TPM authentication handle. The TrouSerS TSS Low Level Design describes the same mapping contract; absence of a mapping returns an internal error.
- When a saved auth-context blob is present, `auth_mgr_check` calls `TPM_LoadAuthContext`; the helper constructs TPM ordinal `0xB7`. TCG TPM Main Part 2 Section 17 classifies `TPM_LoadAuthContext` as RQU, without AUTH1/AUTH2. This is session-context restoration, not a check of the operating-system caller or owner secret.
- Exact direct calls to `auth_mgr_check` were verified in `TCSP_CreateCounter_Internal` (call at `0x2a96e`), `TCSP_IncrementCounter_Internal` (call at `0x2aa76`), `TCSP_ReleaseCounter_Internal` (call at `0x2ab4d`), and `TCSP_ReleaseCounterOwner_Internal` (call at `0x2ac2d`). `TCSP_ReadCounter_Internal` does not directly call it; it follows a separate TCS-context validation path and submits `TPM_ORD_ReadCounter` (`0xDE`).
- The normative TPM ordinal table classifies CreateCounter (`0xDC`), IncrementCounter (`0xDD`), ReleaseCounter (`0xDF`), and ReleaseCounterOwner (`0xE0`) as AUTH1 commands. ReadCounter (`0xDE`) and LoadAuthContext (`0xB7`) are RQU commands without AUTH1/AUTH2. The TCS auth mapping check is therefore a distinct layer from TPM command-level AUTH1.
- **Verified:** exact-binary code inclusion, TCS context/auth-handle mapping, saved TPM auth-session restoration call path, and the different ReadCounter path. **UNVERIFIED:** local service/socket/IPC permissions, runtime RPC reachability, effective command filtering, owner-secret/session custody, actual successful/failed AUTH1 behavior, and local process isolation.
- All work was static/read-only. No TrouSerS package was installed, no daemon was started, no TSS counter method or TPM command was invoked, no TPM/NV/ownership/key state was changed, and active counter ID `0x033C55B0` remains untouched. The separate fanless development host's TPM profile remains unverified.
- References: TCG, [TPM Main Part 2, Section 17 normative ordinal table](https://medias.cdn.trustedcomputinggroup.org/production/TPM_Main_Part_2_TPM_Structures_v1_2_rev116_01032011_8678877136.pdf); TrouSerS, [TSS Low Level Design, `auth_mgr_check`](https://ftp.iij.ad.jp/pub/NetBSD/NetBSD-release-9/src/crypto/external/cpl/trousers/dist/doc/LTC-TSS_LLD_08_r2.pdf#page=60); detailed evaluation in [TPM 1.2 Monotonic-Counter Evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md).

