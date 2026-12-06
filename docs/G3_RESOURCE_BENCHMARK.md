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

## Recorded measurements — 2026-12-06

The six profiles below were run on the same Linux Mint 22.3 machine. Each profile was run once as a separate process, with five in-process benchmark iterations. The phase timings are the program's reported medians for those five iterations; they are not medians across three independent process runs.

| Profile | Findings | Review median | Schema-v2 median | JSON median | Report bytes | Peak RSS | Process elapsed |
|---|---:|---:|---:|---:|---:|---:|---:|
| Small (10 files / 32 KiB) | 0 | 2 µs | 68 µs | 7 µs | 1,931 | 2,244 KiB | <0.01 s |
| Medium (100 files / 256 KiB) | 0 | 13 µs | 569 µs | 16 µs | 1,935 | 2,452 KiB | 0.01 s |
| Large (500 files / 1 MiB) | 0 | 62 µs | 2,428 µs | 15 µs | 1,936 | 3,252 KiB | 0.02 s |
| File bound (1,000 files / 1 MiB) | 0 | 101 µs | 2,683 µs | 15 µs | 1,939 | 3,316 KiB | 0.02 s |
| Patch bound (1,000 files / 2 MiB) | 0 | 134 µs | 5,096 µs | 15 µs | 1,939 | 4,388 KiB | 0.04 s |
| Finding-heavy (1,000 files / 2 MiB) | 4 | 734 µs | 6,829 µs | 356 µs | 71,793 | 4,744 KiB | 0.06 s |

All six processes exited successfully (exit status 0). The maximum observed process peak RSS was 4,744 KiB (about 4.63 MiB) in the finding-heavy profile. The per-process `time -v` output reported zero major page faults and zero process swap-outs for each run.

### Recorded environment

- OS: Linux Mint 22.3 (`VERSION_ID=22.3`)
- Kernel: Linux 7.0.0-44-generic, x86_64
- CPU: Intel Celeron N3350 @ 1.10 GHz; 2 cores / 2 threads
- Memory: 7.6 GiB RAM reported by `free -h`
- Storage: DOGFISH SSD 256 GB; rotational flag 0
- zram: 3.8 GiB device
- Rust: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`
- Cargo: `cargo 1.99.1 (5f94df478 2026-08-27)`
- Build: release example; `CARGO_BUILD_JOBS=2`
- Release build time: 4m05s (excluded from benchmark process timings)

The host-level `free -h` snapshot showed 5.8 GiB swap total, with 1.4 GiB already used and 4.4 GiB free. This is a host snapshot, not evidence that these benchmark processes caused swap use. The separate per-process `time -v` reports showed `Swaps: 0`.

### Measurement limitations

- Each workload was measured in one independent process; no claim of three independent process repetitions is made.
- The phase timings are five-iteration in-process medians, while process elapsed time and peak RSS are single-process observations.
- Peak RSS includes process startup and synthetic fixture construction. It is not the incremental memory cost of review alone or a measurement of the entire Guardian application.
- The workload is synthetic and offline. It does not represent real PR size distributions, GitHub network/response-body memory, concurrent work, long-running operation, or desktop-wide memory use.
- These measurements are an encouraging result on this specific device, not a universal 8 GiB compatibility guarantee or a performance guarantee.

## Repeated measurements — 2026-12-06

After the initial single-process observations above, every profile was run three additional times as a separate process on the same device and release binary. Each process used five in-process benchmark iterations. The raw JSON, stderr, exit status, and `/usr/bin/time -v` output were retained locally in `g3-resource-repeat-20261206-074514/`; these raw files were not committed to the repository.

| Profile | Files / patch bytes | Review median range | Schema-v2 median range | JSON median range | Report bytes | Peak RSS range | Process elapsed range |
|---|---:|---:|---:|---:|---:|---:|---:|
| Small | 10 / 32 KiB | 2–3 µs | 68–69 µs | 7 µs | 1,931 | 2,116–2,204 KiB | <0.01 s (rounded) |
| Medium | 100 / 256 KiB | 9–10 µs | 532–570 µs | 8–10 µs | 1,935 | 2,440–2,516 KiB | <0.01 s (rounded) |
| Large | 500 / 1 MiB | 61–65 µs | 2,428–3,190 µs | 14–16 µs | 1,936 | 3,160–3,300 KiB | 0.02 s |
| File bound | 1,000 / 1 MiB | 106–118 µs | 2,713–3,040 µs | 15–16 µs | 1,939 | 3,396–3,472 KiB | 0.02 s |
| Patch bound | 1,000 / 2 MiB | 130–161 µs | 4,683–4,935 µs | 15–16 µs | 1,939 | 4,424–4,448 KiB | 0.04–0.05 s |
| Finding-heavy | 1,000 / 2 MiB | 721–773 µs | 6,963–7,504 µs | 337–374 µs | 71,793 | 4,708–4,820 KiB | 0.05–0.07 s |

All 18 repeated processes exited with status 0 and produced empty stderr. Each process-level report recorded zero major page faults and zero swaps. The maximum observed process peak RSS across the repeated runs was 4,820 KiB. The finding-heavy fixture produced four findings in each run; the other five profiles produced zero findings. The phase timing ranges above are ranges across three independent processes, where each process reports its own five-iteration median; they are not pooled per-iteration measurements.

The host had approximately 3.2 GiB available memory before the finding-heavy runs and remained at approximately 3.1 GiB afterward. Host-level zram usage was already approximately 1.4 GiB and remained stable; this is not evidence that the benchmark processes caused swapping. The per-process `time -v` reports recorded `Swaps: 0`.

These repeated measurements satisfy the benchmark protocol's three-independent-process repetition requirement for all six synthetic profiles on this one device. They do not close the other G3.3 evaluation gaps or establish production accuracy, full-application memory use, concurrency, long-running behavior, private-repository operation, or universal 8 GiB compatibility.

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

## Platform compatibility policy

Guardian is intended to be portable across Debian-based Linux distributions. For the immediate development phase, **Linux Mint 22.3 is the active working platform**. Debian 13 Trixie remains the planned primary Debian reference platform, with dedicated validation deferred until the user migrates the machine. Compatibility is an engineering target, not a claim that every listed distribution has already been tested.

| Platform | Intended status | Verification status |
|---|---|---|
| Linux Mint 22.3 | Immediate development and validation platform | Resource benchmark recorded; full application compatibility still requires build/runtime checks |
| Debian 13 Trixie | Planned primary Debian reference platform | Deferred; not yet verified |
| Debian 12 Bookworm | Future compatibility target | Not yet verified |
| Debian Testing | Forward-compatibility target | Not yet verified |
| Ubuntu LTS | Compatibility target | Not yet verified |
| Other Debian derivatives | Best effort | Not yet verified |

### Portability principles

- Keep the deterministic review engine portable and avoid distribution-specific assumptions.
- Prefer stable Rust and Linux interfaces; document any minimum kernel, compiler, or system-library requirements when established.
- Do not make systemd a requirement for core review functionality. Service integration, if added, must remain optional.
- Keep packaging and installation concerns separate from the core review engine.
- Detect optional system capabilities rather than assuming a particular init system, desktop environment, swap configuration, or hardware feature.
- Keep GitHub connectivity and optional model integrations separate from offline deterministic review.
- Add distribution-specific CI or runtime checks only where they provide meaningful coverage and can be maintained.

### Deferred Debian 13 validation plan

After the machine moves to Debian 13 Trixie, repeat the six benchmark profiles on the same hardware and record the Debian kernel, Rust/Cargo versions, memory/swap state, and power/thermal conditions. This will provide a useful same-hardware comparison with the Linux Mint baseline above.

A separate compatibility pass should verify installation prerequisites, build/check/test/Clippy, CLI startup and offline review behavior on Debian 13. Debian 12, Debian Testing, Ubuntu LTS, and other targets should be treated as compatibility targets only after their respective checks run successfully.

Do not describe Guardian as verified on all Debian-based distributions until those checks have actually been completed. The current Linux Mint benchmark does not establish Debian 13 compatibility, nor does it prove compatibility with every Debian derivative.
