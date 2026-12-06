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

The program prints machine-readable JSON containing median timings across the requested in-process iterations for the review, schema-v2 construction, and JSON serialization phases, plus serialized report size and output counts. `/usr/bin/time -v` reports process-level elapsed time, CPU utilization, and maximum resident set size (peak RSS). Its peak RSS includes runtime startup and synthetic fixture construction, not only the timed review phase.

Run each profile at least three times in separate processes for a more stable machine-level result. Retain the raw JSON and `time -v` output. Record the date, CPU model, physical RAM, storage type, OS/kernel, Rust version, power profile, and whether the machine was thermally constrained. Use medians across independent process runs for machine-level comparisons. Do not compare results from different machines without recording their configurations.

## Measured run: 2026-12-06

### Environment

| Component | Observed value |
|---|---|
| OS | Linux Mint 22.3 (`VERSION_ID=22.3`) |
| Kernel | Linux 7.0.0-44-generic x86_64 |
| CPU | Intel Celeron N3350 @ 1.10 GHz |
| CPU topology | 2 cores, 2 threads, 1 socket |
| Installed memory | 7.6 GiB |
| SSD | DOGFISH SSD 256GB; `lsblk` reported `ROTA=0` |
| zram device | `zram0`, 3.8 GiB |
| Rust | rustc 1.99.1 (58cf8f9c3 2026-10-13) |
| Cargo | cargo 1.99.1 (5f94df478 2026-08-27) |

The memory snapshot taken with `free -h` showed 3.2 GiB used, 1.4 GiB free, 3.6 GiB buff/cache, and 4.3 GiB available. The system reported 5.8 GiB swap total, with 1.4 GiB already used at the time of the snapshot. These are system-wide values captured separately from the benchmark processes; they are not attributable to the benchmark. The power profile and thermal state were not recorded.

The release benchmark build completed successfully in 4 minutes 5 seconds using `CARGO_BUILD_JOBS=2`. Compilation time is excluded from all runtime measurements below.

### Results

Each profile was run once as a separate process with `--iterations 5`. The phase timings below are the benchmark program's medians across those five in-process iterations. Peak RSS and elapsed time are from that process's `/usr/bin/time -v` output. These are single-process observations, not medians across three independent process runs.

| Profile | Files | Patch bytes | Findings | Review median | Schema-v2 build median | JSON median | Report bytes | Peak RSS | Elapsed | Exit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Small | 10 | 32 KiB | 0 | 2 µs | 68 µs | 7 µs | 1,931 | 2,244 KiB | <0.01 s | 0 |
| Medium | 100 | 256 KiB | 0 | 13 µs | 569 µs | 16 µs | 1,935 | 2,452 KiB | 0.01 s | 0 |
| Large | 500 | 1 MiB | 0 | 62 µs | 2,428 µs | 15 µs | 1,936 | 3,252 KiB | 0.02 s | 0 |
| File bound | 1,000 | 1 MiB | 0 | 101 µs | 2,683 µs | 15 µs | 1,939 | 3,316 KiB | 0.02 s | 0 |
| Patch bound | 1,000 | 2 MiB | 0 | 134 µs | 5,096 µs | 15 µs | 1,939 | 4,388 KiB | 0.04 s | 0 |
| Finding-heavy | 1,000 | 2 MiB | 4 | 734 µs | 6,829 µs | 356 µs | 71,793 | 4,744 KiB | 0.06 s | 0 |

All six processes exited successfully. Each `time -v` report showed zero major page faults and `Swaps: 0` for that process. This does not mean the host had no pre-existing swap use: the separate system snapshot showed 1.4 GiB swap already used.

The maximum observed peak RSS was 4,744 KiB (about 4.63 MiB) for the finding-heavy workload. The maximum ordinary input profile used 4,388 KiB (about 4.29 MiB). The finding-heavy report contained four findings and serialized to 71,793 bytes.

### Interpretation of this run

On this specific low-power, dual-core device, all six bounded synthetic workloads completed successfully. The observed process peak RSS remained below 5 MiB, and the finding-heavy run completed in 0.06 seconds of process wall time. These results are encouraging for the isolated deterministic review/report path.

The finding-heavy case increased work and output size: compared with the ordinary maximum-input case, it produced four findings, a 71,793-byte report, and higher review, report-construction, serialization, and peak-RSS measurements.

These measurements do not establish a total-application memory budget, a universal performance target, or a guarantee for all 8 GiB systems. In particular, they do not include the memory footprint of a long-running Guardian process, GitHub networking and response bodies, concurrent tasks, large real-world evidence excerpts beyond this fixture, a desktop environment, or other applications.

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

Compilation and correctness gates do not prove performance. Actual resource measurements must be run and recorded on the target device before setting or claiming a performance budget.
