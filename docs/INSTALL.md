# Installation and upgrades

Syntra Guardian is currently distributed as source code. There are no prebuilt binary downloads or tagged releases yet, and this guide does not imply a crates.io publication or release.

## Requirements

- Linux (the current CI checks run on Ubuntu; the maintainer's local development environment is Linux Mint 22.3). The Debian 13 Trixie source-install, fast-forward update, binary-replacement, package-removal, source-preservation, and user-configuration-preservation lifecycle was validated by the dedicated CI workflow added in PR #77; all post-merge checks passed on main commit `43df1bc0a96c042cf4e9d746b58f84e6283b6694`.
- Rust 1.88 or newer, with Cargo. Rust 1.88 is the project's declared minimum supported Rust version (MSRV).
- Git.
- A native C toolchain and CMake for building the AWS-LC-backed cryptographic dependency. On Debian or Ubuntu, the usual packages are `build-essential` and `cmake`.

Install the native build tools on Debian or Ubuntu:

```sh
sudo apt-get update
sudo apt-get install --no-install-recommends build-essential cmake git
```

Install Rust using the official instructions at [rustup.rs](https://rustup.rs/), then confirm the toolchain:

```sh
rustc --version
cargo --version
```

The Rust compiler must be version 1.88 or newer.

## Install from the source repository

Clone the repository into the documented `$HOME/syntra_guardian` checkout path and install the `guardian` executable into the user's local prefix. The fixed checkout path keeps the update commands below consistent regardless of the directory from which installation begins:

```sh
git clone https://github.com/gd2bk1ng/syntra_guardian.git "$HOME/syntra_guardian"
cd "$HOME/syntra_guardian"
cargo install --path . --locked --root "$HOME/.local"
```

The executable is installed at `$HOME/.local/bin/guardian`. Add that directory to `PATH` if it is not already present:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Add the export to the appropriate shell startup file to make it persistent. No root privileges are needed for the Cargo installation itself.

## Update

Update the source checkout with a fast-forward-only pull, then reinstall the executable:

```sh
cd "$HOME/syntra_guardian"
git pull --ff-only origin main
cargo install --path . --locked --root "$HOME/.local" --force
```

The `--locked` flag requires Cargo to use the committed lockfile. The update command does not change the project's GitHub settings or publish a release.

## Remove

Remove the Cargo-installed package:

```sh
cargo uninstall --root "$HOME/.local" syntra-guardian
```

This removes the installed executable and Cargo's installation record. It does not delete the source checkout or any user configuration.

## Run a review

The legacy invocation reviews a public repository using the schema-v1 report format:

```sh
guardian review OWNER/REPOSITORY PULL_REQUEST_NUMBER
```

For example:

```sh
guardian review gd2bk1ng/syntra_lang 14
```

Guardian emits a JSON report to standard output. Errors are written to standard error and return exit status 2.

### Trusted-base policy mode

Trusted-base mode is opt-in and requires both `--trust-config` and `--report-format v2`. It also requires host-controlled trust configuration and GitHub App installation authentication. Follow the [policy model](POLICY_MODEL.md) and [security model](SECURITY_MODEL.md) before enabling it.

Configure the three GitHub App settings using values from your own installation:

```sh
export SYNTRA_GITHUB_APP_CLIENT_ID="YOUR_APP_CLIENT_ID"
export SYNTRA_GITHUB_APP_INSTALLATION_ID="YOUR_INSTALLATION_ID"
export SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH="$HOME/.syntra-guardian/keys/syntra-guardian-app.pem"
```

Protect the private-key file on Unix:

```sh
chmod 600 "$SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH"
```

Then run a schema-v2 review with the path to the host-controlled trust configuration:

```sh
guardian review OWNER/REPOSITORY PULL_REQUEST_NUMBER \
  --trust-config "$HOME/.syntra-guardian/trust.toml" \
  --report-format v2
```

The example path is illustrative; create and validate the trust file according to the policy model. Never put private-key contents in environment variables, command-line arguments, repository files, logs, or chat. Do not use a write-capable GitHub token. Trusted-base mode fails closed if required App authentication, installation authorization, or policy evidence cannot be verified.

## Security and support boundaries

- Pull-request content is treated as untrusted input and is not executed.
- Guardian retrieves review data; it does not submit GitHub comments or reviews, approve or merge pull requests, push commits, or change repository settings.
- Findings are advisory and require human review. Guardian is not a complete semantic analyzer, SAST product, independent security audit, or SOC 2 certification.
- The current project has source installation instructions only. Prebuilt binaries, tagged releases, and a broad platform support matrix remain future work.
