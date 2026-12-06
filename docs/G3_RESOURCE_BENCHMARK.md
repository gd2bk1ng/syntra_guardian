undefined

## Platform compatibility policy

Guardian is intended to be portable across Debian-based Linux distributions. The project's primary reference platform is **Debian 13 Trixie**. Compatibility is an engineering target, not a claim that every listed distribution has already been tested.

| Platform | Intended status | Verification status |
|---|---|---|
| Debian 13 Trixie | Primary reference platform | Pending dedicated validation |
| Debian 12 Bookworm | Compatibility target | Not yet verified |
| Debian Testing | Forward-compatibility target | Not yet verified |
| Ubuntu LTS | Compatibility target | Not yet verified |
| Linux Mint | Compatibility target | One resource benchmark environment recorded above; broader compatibility not established |
| Other Debian derivatives | Best effort | Not yet verified |

### Portability principles

- Keep the deterministic review engine portable and avoid distribution-specific assumptions.
- Prefer stable Rust and Linux interfaces; document any minimum kernel, compiler, or system-library requirements when established.
- Do not make systemd a requirement for core review functionality. Service integration, if added, must remain optional.
- Keep packaging and installation concerns separate from the core review engine.
- Detect optional system capabilities rather than assuming a particular init system, desktop environment, swap configuration, or hardware feature.
- Keep GitHub connectivity and optional model integrations separate from offline deterministic review.
- Add distribution-specific CI or runtime checks only where they provide meaningful coverage and can be maintained.

### Debian 13 validation plan

When the target machine moves to Debian 13 Trixie, repeat the six benchmark profiles on the same hardware and record the Debian kernel, Rust/Cargo versions, memory/swap state, and power/thermal conditions. This will provide a useful same-hardware comparison with the Linux Mint baseline above.

A separate compatibility pass should verify installation prerequisites, build/check/test/Clippy, CLI startup and offline review behavior on Debian 13. Debian 12, Debian Testing, Ubuntu LTS, and Linux Mint should be treated as additional compatibility targets only after their respective checks run successfully.

Do not describe Guardian as verified on all Debian-based distributions until those checks have actually been completed. The current Linux Mint benchmark does not establish Debian 13 compatibility, nor does it prove compatibility with every Debian derivative.
