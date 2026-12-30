# SyntraKey rollback-anchor host inventory

**Status:** Read-only evidence collection helper. It does not select a backend and does not implement rollback protection.

The next anti-rollback design step is to verify the hardware capabilities on the actual target. The development environment and the bootable Syntra OS test installation are separate environments. Run the inventory on each machine independently and label the output by environment. Do not substitute an offline Remote Desktop Commander device report for the active development host.

## Run

From the repository root on Debian 13:

    bash scripts/ci/syntrakey-rollback-anchor-inventory.sh

The script runs without root where permissions allow. It reports the OS/kernel, presence and access metadata of `/dev/tpm0` and `/dev/tpmrm0`, TPM sysfs version fields, and tooling appropriate to the detected generation. It refuses generation-specific probing when the sysfs generation is absent or ambiguous.

For TPM 1.2, the helper reports only whether the `trousers`/`tpm-tools` packages and selected executables (`tcsd`, `tpm_version`, and `tpm_nvinfo`) are present. It does not invoke those executables, start the TSS daemon, or access NV indices. For TPM 2.0, it runs only selected `tpm2_getcap` fixed/variable property queries, each bounded by five seconds, when `tpm2-tools` is already installed. It never installs packages.

The helper does not run provisioning, hierarchy, key, PCR, NV-read, NV-write, clear, or ownership-change commands. In particular, availability of `tpm-tools` is not permission to use its state-changing commands.

## Data intentionally excluded

The report omits device serial numbers, EK/AK public areas, key handles, PCR contents, NV index contents, unique identifiers, and secret material. Review output before sharing it outside the engineering team.

## Important interpretation

- A device node proves only that a driver exposed an interface; it does not prove a usable secure atomic checkpoint interface.
- A sysfs major version of `1` selects the TPM 1.2 reporting path; a major version of `2` selects the TPM 2.0 reporting path. Unknown or multiple device generations are not probed automatically.
- TPM 1.2 `tpm_version` and `tpm_nvinfo --list-only` results, package/tool availability, and TPM 2.0 `tpm2_getcap` output are read-only observations, not proof of durability under power loss, access isolation, reset resistance, or atomic multi-step updates.
- `tpm_nvinfo --list-only` reports index identifiers, not contents or authorization values. It does not reveal whether a proposed counter backend can atomically bind an evidence digest.
- Debian 13's `tpm-tools` package contains state-changing utilities as well as inspection utilities. Do not invoke TPM clear, ownership, NV define/release, or NV write operations during inventory.
- A TPM NV counter alone is not a valid rollback anchor. The complete pending/commit/readback/recovery contract in `SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md` must be demonstrated by a backend.
- Missing hardware, permissions, tools, or capabilities must not trigger an automatic fallback to local SQLite-only operation when rollback protection is required.

Do not provision or define NV indices during this inventory phase.

## TPM 1.2 read-only query references

- [`tpm_version(1)`](https://manpages.debian.org/trixie/tpm-tools/tpm_version.1.en.html) reports TPM version and manufacturer information.
- [`tpm_nvinfo(8)`](https://manpages.debian.org/trixie/tpm-tools/tpm_nvinfo.8.en.html) supports `--list-only` to list defined NV area identifiers without displaying detailed area information.

These commands are diagnostic only. No command in this inventory creates a monotonic counter or reads/writes NV index contents.


## TPM 1.2 monotonic-counter capability probe — merged; physical test passed

**Status:** The read-only capability probe and its deterministic tests are merged in Guardian PR #176 at \`71b247aa6762588d8a6a12f42b2a3759ee50ad89\`. This is diagnostic code only; it does not select a backend or implement rollback protection.

The probe calls only \`Tspi_TPM_GetCapability\` for these four \`TSS_TPMCAP_PROPERTY\` sub-capabilities:

- \`TSS_TPMCAP_PROP_COUNTERS\` (\`0x24\`): available monotonic counters.
- \`TSS_TPMCAP_PROP_MAXCOUNTERS\` (\`0x25\`): maximum counter count.
- \`TSS_TPMCAP_PROP_ACTIVECOUNTER\` (\`0x26\`): active counter identifier.
- \`TSS_TPMCAP_PROP_MIN_COUNTER\` (\`0x27\`): minimum increment interval, in tenths of a second.

### TrouSerS TSP ABI and byte order

The caller passes the four-byte sub-capability as a native, aligned TSS \`UINT32\` byte buffer. TrouSerS converts that value to TPM wire order internally before issuing the TCS request. For a four-byte \`UINT32\` property response, TrouSerS converts the TPM wire value back to host byte order before returning it from \`Tspi_TPM_GetCapability\`. The probe therefore passes an aligned \`UINT32\` and copies the returned native value with \`memcpy\`; it must not manually encode/decode TPM wire order around the TSP API.

The deterministic mock models this TSP contract rather than the raw TPM transport. Asymmetric test values are used to catch byte-order mistakes. CI compiles against Debian/Ubuntu TSS headers and runs the mock without a daemon or TPM.

### Daemon startup scope

The probe itself asks only for the four properties above. Starting \`tcsd\` is a separate operation and does additional startup work: it opens the TPM device, reads TPM version and supported-command/property information, initializes in-memory authorization/event-log structures, and on TPM 1.2 performs read-only key-handle and key-status capability discovery for owner-evict handling. This is broader than the probe's four queries and must be included in the physical-test scope.

The reviewed TrouSerS startup path does not create or increment monotonic counters, define NV indices, read NV contents, write NV contents, clear the TPM, or change TPM ownership. It initializes a system-persistent-store cache on disk; any controlled run must redirect \`system_ps_file\` to a temporary directory so the default \`/var/lib/tpm/system.data\` is never used.

### Controlled execution boundary

- Do not install `trousers`, `libtspi1`, or `libtspi-dev` with the package manager for this diagnostic. Debian's `trousers` maintainer script enables the packaged service and attempts to start it during package configuration.
- Stage the Debian packages with `apt-get download` and extract them using `dpkg-deb -x` into a temporary directory. This avoids package installation and maintainer scripts; use the extracted `tcsd` binary and TSS client library directly.
- The extracted default `/etc/tcsd.conf` is not an installed configuration: extraction leaves it owned by the extracting user and mode `0644` because `postinst` has not run. Do not use it unchanged.
- For Debian's patched TrouSerS configuration contract, generate a separate temporary config owned by `root:tss` with mode `0640`. This is the owner/group/mode applied by Debian's `postinst`; it allows `tss` to read the file through its group while preventing the daemon account from changing daemon settings. Do not use the historical upstream `tss:tss 0600` rule for this Debian package.
- Set `system_ps_file` to a file under a temporary directory owned by `tss:tss` with mode `0700`; never use the default `/var/lib/tpm/system.data`. Keep `remote_ops` unset (default denies remote TCS operations), bring up only loopback inside a private network namespace, and run the probe in that same namespace.
- Run the extracted daemon directly as unprivileged `tss` in foreground mode (`-f -c <temporary-config>`); do not enable or invoke the packaged systemd/SysV service. The packaged systemd unit has no explicit `User=` setting, while the SysV script specifies `tss`.
- Bound daemon and probe execution, terminate the daemon, and remove the temporary runtime directory on exit. The daemon's startup capability discovery is additional TPM read activity beyond the four probe properties, but the reviewed path does not create/increment counters or define/read/write NV data.
### Syntra OS test-host physical capability result — 2026-12-30

**Status: HARDWARE CAPABILITY QUERY PASSED.** The user ran the merged probe against the physical TPM 1.2 in an isolated network namespace on the separate Debian 13 Trixie Syntra OS test host (`syntra`).

Staging and execution conditions:

- Debian packages `trousers`, `libtspi1`, `libtspi-dev`, and `libssl-dev` were downloaded and extracted only; none was installed and no maintainer script was run.
- The extracted `tcsd` ELF dependencies resolved; the probe compiled against the extracted TSS headers and `libtspi`, and its help path passed.
- A generated temporary config used Debian's `root:tss 0640` config ownership/mode, `system_ps_file` under a temporary `tss:tss 0700` store, and left `remote_ops` unset (default deny).
- The daemon ran directly in foreground as unprivileged `tss` in a private network namespace with loopback only. It reported `TCSD ... up and running`; the probe exited `0`; the daemon shutdown handler reported `Isolated daemon stopped.`

Observed output:

| TSS capability property | Observed value | Interpretation |
|---|---:|---|
| `TSS_TPMCAP_PROP_COUNTERS` | `3` | Three monotonic counters reported available at query time; the count may vary. |
| `TSS_TPMCAP_PROP_MAXCOUNTERS` | `4` | Maximum counter count supported by `TPM_CreateCounter`. |
| `TSS_TPMCAP_PROP_ACTIVECOUNTER` | `54285744` (`0x033C55B0`) | Non-sentinel active `TPM_COUNT_ID`; this is an identifier, **not** the counter's monotonic value. Provenance/ownership is unknown. |
| `TSS_TPMCAP_PROP_MIN_COUNTER` | `0` tenths of a second | Reported minimum interval between increment invocations is zero tenths of a second; this is not a throughput or durability guarantee. |

The TCG TSS 1.2 specification defines these properties as the available-counter count, maximum counter count, current counter ID (with `0xffffffff` meaning no active counter), and minimum increment interval in tenths of a second. References: [TCG TSS 1.2, monotonic-counter capability properties](https://trustedcomputinggroup.org/wp-content/uploads/TSS_Version_1_2_Level_1_FINAL_181aaefec7.pdf) and [TCG TPM 1.2 Part 1, monotonic counter](https://medias.cdn.trustedcomputinggroup.org/production/mainP1DPrev103_83f88abe9a.pdf).

The daemon log also emitted `TCSD TDDL ioctl: (25) Inappropriate ioctl for device`, immediately followed by `Falling back to Read/Write device support` and `TCSD ... up and running`. This is the TrouSerS TDDL fallback path, not a daemon-start failure; Debian bug #739485 records the same sequence followed by successful startup ([Debian bug report](https://bugs.debian.org/cgi-bin/bugreport.cgi?bug=739485)).

**Safety and interpretation:** the probe called only `Tspi_TPM_GetCapability` for the four properties. The reviewed daemon startup path performs additional read-only capability discovery. Neither creates/increments a counter, defines/reads/writes/releases NV data, clears the TPM, nor changes ownership. The test did not identify who owns the reported active counter. Do not attempt to use, increment, or release that counter. No package was installed and no TPM mutation was in scope.

**What this verifies:** this TPM exposes the queried monotonic-counter capability properties through TrouSerS. It does **not** establish a usable SyntraKey rollback-anchor backend, atomic compare-and-advance, reset/power-loss durability, resistance to TPM clear/replacement, independent authorization, or correct crash recovery. No counter was created or incremented for this test.

### Syntra OS test-host preflight — 2026-12-30

User-reported preflight on the separate Debian 13 Trixie test host (\`syntra\`):

- Architecture \`amd64\`; \`/usr/bin/cc\` is present.
- \`tss\` account UID 102 and \`tss\` group GID 104 exist.
- \`/dev/tpm0\` is a character device owned by \`tss\`, mode \`0660\`.
- No \`tcsd\` process, packaged \`tcsd.service\`/\`trousers.service\`, or TCP port 30003 listener exists.
- Unprivileged \`unshare --net\` is denied; \`sudo unshare --net -- true\` succeeds; \`sudo runuser -u tss -- id\` succeeds.

No packages have been installed. Temporary staging downloaded and extracted Debian packages without running maintainer scripts; the extracted daemon dependencies resolved, and the probe compiled and passed its `--help` path. The bounded physical read-only capability query subsequently passed with exit status 0; see the result section above.

The four capability values are diagnostic only. They do not establish a durable monotonic-counter protocol, atomic digest binding, reset resistance, power-fail durability, or suitability as SyntraKey's independent rollback anchor.
