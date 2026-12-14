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
