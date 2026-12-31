# SyntraKey rollback-anchor model

This isolated Rust crate is a deterministic, in-memory reference model for the
backend-neutral protocol in
[docs/SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md](../../docs/SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md).

It makes state transitions and fail-closed recovery decisions executable and
adversarially testable before a durable backend is selected.

## Scope

- Complete checkpoint tuple: protocol version, anchor identity, store identity,
  generation, evidence sequence/digest, and schema version.
- One exact pending transition and an idempotent commit receipt retaining the complete prepared intent, including the transaction ID, previous/candidate checkpoints, and batch digest.
- Compare-before-prepare against the full active checkpoint.
- Exactly one generation advance per prepared transition.
- Local SQLite metadata/head/pending-marker observations for startup recovery.
- Explicit recovery decisions; unmatched pending state never auto-aborts.
- A reference coordinator gate that admits a new prepare only after reconciliation returns exactly `OpenNormally`.
- A distinct live-operation resolver for ambiguous prepare responses, requiring the exact retained intent; startup recovery remains separately fail-closed.
- An exact-operation completion gate that requires both normal finalized reconciliation and a matching complete commit receipt before a coordinator may return success.
- A deterministic startup-recovery crash-boundary matrix for prepare, local commit, anchor commit, and local finalization observations.
- Concurrency, ambiguous-response, stale-restore, integrity-failure,
  identity-mismatch, and crash-boundary tests.

## Explicit non-goals

This is **not** a production anchor, durable store, cryptographic journal,
TPM adapter, authorization coordinator, or security boundary. It performs no
filesystem, SQLite, network, cryptographic, or TPM I/O. It does not generate
random IDs, authenticate state, prove storage atomicity, or provide power-loss
durability. All identifiers and digests are fixture inputs.

A real backend must independently prove authentication, identity custody,
durable writes, atomicity or safe torn-write recovery, readback semantics,
reset/replacement detection, and the complete fault-injection acceptance
matrix. Passing these model tests is necessary but not sufficient for backend
selection or a rollback-resistance claim.

## Run

From this directory:

```sh
cargo fmt -- --check
cargo check --all-targets --locked
cargo test --all-targets --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
```

The dedicated GitHub Actions workflow runs the same commands on Rust 1.88 and
stable.
