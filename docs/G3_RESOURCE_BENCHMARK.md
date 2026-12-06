# G3.3b Resource Benchmark

## Purpose

This benchmark measures the existing deterministic Guardian review path on bounded, synthetic inputs. It is an offline measurement tool, not a production feature and not a performance guarantee. It invokes the production `review()` function, builds the production schema-v2 report, and serializes that report.

No GitHub requests, model APIs, network access, PR-controlled code execution, or additional dependencies are used.

## Workloads

Use separate processes so `/usr/bin/time -v` reports peak resident memory for each workload independently.

| Profile | Files | Patch bytes | Purpose |
|---|---:|---:|---|
| Small | 10 | 32 KiB | Small ordinary PR |
| Medium | 100 | 256 KiB | Typical bounded input |
| Large | 500 | 1 MiB | Larger review |
| File bound | 1,000 | 1 MiB | Maximum file count |
| Patch bound | 1,000 | 2 MiB | Maximum retained patch bytes |
| Finding-heavy | 1,000 | 2 MiB | Workflow, Rust, test, and dependency signals |

The finding-heavy fixture is intentionally synthetic. Its generated paths and patches exercise current lexical rules; it is not a representative distribution of real pull requests.

## Build and run

Build once, outside the timed measurement:

```sh
CARGO_BUILD_JOBS=2 cargo build --release --example guardian_resource_benchmark --locked
```

Run the small workload:

```sh
/usr/bin/time -v target/release/examples/guardian_resource_benchmark \
  --files 10 --patch-bytes 32768 --iterations 5
```

Run the medium workload:

```sh
/usr/bin/time -v target/release/examples/guardian_resource_benchmark \
  --files 100 --patch-bytes 262144 --iterations 5
```

Run the large workload:

```sh
/usr/bin/time -v target/release/examples/guardian_resource_benchmark \
  --files 500 --patch-bytes 1048576 --iterations 5
```

Run the maximum file-count workload:

```sh
/usr/bin/time -v target/release/examples/guardian_resource_benchmark \
  --files 1000 --patch-bytes 1048576 --iterations 5
```

Run the maximum patch-budget workload:

```sh
/usr/bin/time -v target/release/examples/guardian_resource_benchmark \
  --files 1000 --patch-bytes 2097152 --iterations 5
```

Run the finding-heavy maximum workload:

```sh
/usr/bin/time -v target/release/examples/guardian_resource_benchmark \
  --files 1000 --patch-bytes 2097152 --iterations 5 --finding-heavy
```

The program prints machine-readable JSON containing median wall-clock times for the review, schema-v2 construction, and JSON serialization phases, plus serialized report size and output counts. `/usr/bin/time -v` reports process-level elapsed time, CPU utilization, and maximum resident set size (peak RSS). Its peak RSS includes runtime startup and synthetic fixture construction, not only the timed review phase.

Run each profile at least three times on an otherwise idle machine and retain the raw JSON and `time -v` output. Record the date, CPU model, physical RAM, storage type, OS/kernel, Rust version, power profile, and whether the machine was thermally constrained. Use medians across independent process runs for machine-level comparisons. Do not compare results from different machines without recording their configurations.

## 8 GiB fanless-device protocol

- Close unrelated memory-heavy applications and allow the machine to reach a stable idle state.
- Use the release binary; do not include compilation in runtime measurements.
- Start with the small and medium profiles. Proceed to larger profiles only if memory pressure remains controlled.
- Use `CARGO_BUILD_JOBS=2` for compilation on constrained devices.
- Do not run repeated stress loops or simultaneous benchmark processes.
- Record whether swap was enabled and whether the run experienced swap-in/swap-out activity. Do not change system swap, zram, or kernel settings as part of this benchmark.
- Stop if the desktop becomes unresponsive, sustained swapping begins, or the device shows thermal throttling.

## Interpretation and limitations

- The benchmark characterizes this implementation and these synthetic inputs only. It does not establish a universal sub-second target, a 50 MiB RSS target, production precision/recall, or superiority over other tools.
- Peak RSS is process-wide and includes allocator/runtime overhead and fixture construction. It is not a direct measure of incremental review memory.
- The example creates the synthetic snapshot before timing the review phases. The reported phase timings exclude fixture generation.
- The schema-v2 timing includes the production review call performed internally by `ReviewReportV2::from_snapshot`.
- JSON serialization is measured separately after schema-v2 construction.
- The 2 MiB patch profile tests the review path at the configured bound; it does not test the host adapter's collection behavior or kernel memory management.
- Results from one laptop or fanless device must not be generalized to all 8 GiB systems.
- SSD-backed swap is not equivalent to RAM. This benchmark does not alter or benchmark swap, zram, zswap, page cache, memory mapping, or SSD endurance. Those require a separate system-level experiment with explicit safety limits and storage-health monitoring.

## Reproducibility and verification

The benchmark is an example target and adds no runtime dependency. Verify it with:

```sh
rustfmt --check --edition 2024 examples/guardian_resource_benchmark.rs
CARGO_BUILD_JOBS=2 cargo check --all-targets --locked
CARGO_BUILD_JOBS=2 cargo test --all-targets --locked
CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings
git diff --check
```

Compilation and correctness gates do not prove performance. Actual resource measurements must be run and recorded on the target 8 GiB device before setting or claiming a performance budget.
