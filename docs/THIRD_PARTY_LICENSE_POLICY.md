# Third-party license policy

**Status:** Approved by the project maintainer on 2026-12-16; implementation merged to `main` in PR #78 by rebase (merge commit `979b8f164b834d9eb75a7407c788fc460b0efb4c`). All seven exact-head PR checks and all six returned post-merge check runs completed SUCCESS. The `Deny unapproved licenses and preserve attributions` context is now required by the active `Protect main` ruleset; API read-back on 2026-12-16 verified all five required contexts and strict branch freshness. Human source/notice review remains required. This is a project policy decision, not legal advice or a legal opinion.

## Scope and default rule

The policy applies to the active locked Cargo dependency graph for all Guardian features, including reachable transitive, build, and development dependencies. Optional features of transitive crates that Guardian does not activate remain in Cargo metadata but are not part of the active graph or license-text report; if a Guardian feature change activates them, the CI checks evaluate them. Unknown, missing, or newly introduced license expressions in the active graph fail closed until reviewed and explicitly approved. A passing automated check does not prove that package metadata perfectly describes all source code; source-level attribution and license review remain required.

## Globally accepted SPDX identifiers

- `MIT`
- `Apache-2.0`
- `ISC`
- `BSD-3-Clause`
- `Zlib`
- `Unicode-3.0`

An SPDX expression containing `OR` is satisfied using an accepted alternative. Every required term in an `AND` expression must be accepted. `cargo-about` prefers MIT before Apache-2.0 where both are available.

## Narrow exception

`webpki-roots` **1.0.12** is the only approved exception for `CDLA-Permissive-2.0`. The exception is package- and version-specific; it does not authorize CDLA for other packages or later versions. The package's agreement text must accompany any redistribution of its covered data, as required by that license.

For `r-efi` 6.0.0, select the MIT alternative in its declared `MIT OR Apache-2.0 OR LGPL-2.1-or-later` expression. LGPL is not globally accepted.

## Enforcement and evidence

- `deny.toml` enforces the allowlist and the exact `webpki-roots` exception. The workflow downloads the official x86_64-musl release binaries for cargo-deny 0.22.3 and cargo-about 0.9.3 and verifies their pinned SHA-256 digests before execution.
- `about.toml` and `about.hbs` generate a license-text inventory for the active all-features dependency graph, with MIT-first alternative selection.
- `scripts/ci/collect-third-party-attributions.py` separately collects `AUTHORS`, `COPYING`, `COPYRIGHT`, `NOTICE`, and `NOTICES` files (including package-specific attribution material not represented by SPDX license text).
- `.github/workflows/license-policy.yml` pins `cargo-deny` 0.22.3 and `cargo-about` 0.9.3, checks the policy, and retains generated license/attribution evidence as a 90-day workflow artifact.
- The workflow examines all features and includes development and build dependencies. It does not silently waive unapproved licenses or failed attribution collection.

Any new license identifier, package-specific exception, changed exception version, or license-expression change requires maintainer review before merge. The dependency graph and generated attribution evidence should be reviewed on every dependency change and at least quarterly.

## Human review limitations

Automated SPDX checks evaluate declared license expressions and selected alternatives. They do not establish that a package's declared metadata fully captures embedded code, copied source, notices, patents, trademarks, data licensing, or other obligations. Review the actual source and attribution files for new or materially changed dependencies. Preserve notices and copyright statements with redistributed binaries/source. Obtain qualified legal review when a distribution or commercial use raises uncertainty.

## Current known decisions

- `ring` requires both Apache-2.0 and ISC; both are globally allowed.
- `aws-lc-rs` and `aws-lc-sys` have compound expressions whose required terms are satisfied by the allowlist.
- `unicode-ident` requires Unicode-3.0 plus one of MIT or Apache-2.0; all required terms are allowed.
- `webpki-roots` 1.0.12 is the sole CDLA exception.
- `r-efi` 6.0.0 uses the MIT alternative; LGPL is not globally accepted.
- No blanket GPL, AGPL, LGPL, CDLA, or other copyleft/data-license permission is granted by this policy.

## Reproducible tool inputs and current baseline

The CI workflow uses the official x86_64-unknown-linux-musl release archives and verifies these SHA-256 digests before executing either binary:

- `cargo-deny` 0.22.3: `f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c`
- `cargo-about` 0.9.3: `3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4`

At the current locked dependency baseline (Cargo.lock blob `b3199f7ce6b5d1d24093f75f1e5aabbe998ca89b`), Cargo metadata records 105 external registry packages (106 total including Guardian), 18 distinct declared SPDX expressions, and zero missing license declarations. The active all-features graph rendered by cargo-about contains 102 unique crate/version entries (101 external plus Guardian) across 130 license assignments. Four optional transitive package records are not activated by Guardian's current feature selection (`equivalent` 1.0.3, `hashbrown` 0.17.2, `indexmap` 2.14.2, and `zlib-rs` 0.6.9); they remain visible to Cargo metadata and will be evaluated if activated by a future feature change. The supplementary collector scans all 105 external metadata package records and finds four non-standard attribution files across `cfg_aliases`, `memchr`, `r-efi`, and `rand_core` (5,809 source bytes). The exact generated reports are retained as CI artifacts for each run; regenerate them after dependency or feature changes.
