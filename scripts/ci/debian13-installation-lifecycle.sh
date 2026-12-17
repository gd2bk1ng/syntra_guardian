#!/usr/bin/env bash
set -euo pipefail

: "${REPOSITORY_URL:?REPOSITORY_URL must identify the public source repository}"
UPGRADE_FROM_REF="${UPGRADE_FROM_REF:-14b811894902fd0cfbec3e26d0ae3db95f2c5af4}"
UPGRADE_TO_REF="${UPGRADE_TO_REF:-refs/heads/main}"

if [[ "$(id -u)" -eq 0 ]]; then
  echo "ERROR: lifecycle test must run as an unprivileged user" >&2
  exit 1
fi

# The G3.4 platform gate is specifically Debian 13 (Trixie), not an Ubuntu
# container or a Debian-derived distribution.
# shellcheck disable=SC1091
. /etc/os-release
if [[ "${ID:-}" != debian || "${VERSION_CODENAME:-}" != trixie ]]; then
  echo "ERROR: expected Debian 13 Trixie; found ID=${ID:-unknown} VERSION_CODENAME=${VERSION_CODENAME:-unknown}" >&2
  exit 1
fi

export CARGO_BUILD_JOBS=2
export CARGO_INCREMENTAL=0
export PATH="$HOME/.cargo/bin:$PATH"

printf '%s\n' '=== PLATFORM ==='
printf 'PRETTY_NAME=%s\n' "${PRETTY_NAME:-unknown}"
printf 'USER=%s\n' "$(id -un)"
printf 'UPGRADE_FROM_REF=%s\n' "$UPGRADE_FROM_REF"
printf 'UPGRADE_TO_REF=%s\n' "$UPGRADE_TO_REF"

# Install the documented MSRV toolchain as the unprivileged test user.
curl --proto '=https' --tlsv1.2 --fail --silent --show-error https://sh.rustup.rs \
  | sh -s -- -y --profile minimal --default-toolchain 1.88.0
# shellcheck disable=SC1091
. "$HOME/.cargo/env"
rustup toolchain install 1.88.0 --profile minimal
rustup default 1.88.0
rustc --version
cargo --version
test "$(rustc --version | awk '{print $2}')" = 1.88.0
test "$(cargo --version | awk '{print $2}')" = 1.88.0

SOURCE_DIR="$HOME/syntra_guardian"
INSTALL_ROOT="$HOME/.local"
GUARDIAN_BIN="$INSTALL_ROOT/bin/guardian"
CONFIG_DIR="$HOME/.syntra-guardian"

# The pre-upgrade checkpoint uses the legacy error-based usage response.
# The updated binary exposes a static, zero-exit help path without network access.
assert_legacy_cli_usage() {
  local output_file="$1"
  local status=0
  "$GUARDIAN_BIN" --help > "$output_file" 2>&1 || status=$?
  if [[ "$status" -ne 2 ]]; then
    echo "ERROR: expected legacy CLI usage exit status 2, received $status" >&2
    cat "$output_file" >&2
    return 1
  fi
  if ! grep -Eq 'usage: .*review OWNER/REPOSITORY PULL_REQUEST_NUMBER' "$output_file"; then
    echo 'ERROR: pre-upgrade binary did not emit the expected legacy Guardian review usage' >&2
    cat "$output_file" >&2
    return 1
  fi
}

assert_cli_help() {
  local output_file="$1"
  local status=0
  "$GUARDIAN_BIN" --help > "$output_file" 2>&1 || status=$?
  if [[ "$status" -ne 0 ]]; then
    echo "ERROR: expected updated CLI help exit status 0, received $status" >&2
    cat "$output_file" >&2
    return 1
  fi
  if ! grep -Eq '^usage: guardian review OWNER/REPOSITORY PULL_REQUEST_NUMBER' "$output_file"; then
    echo 'ERROR: updated binary did not emit the expected Guardian review help' >&2
    cat "$output_file" >&2
    return 1
  fi
}

if [[ -e "$SOURCE_DIR" || -e "$INSTALL_ROOT" || -e "$CONFIG_DIR" ]]; then
  echo 'ERROR: test home is not clean; refusing to overwrite existing paths' >&2
  exit 1
fi

printf '%s\n' '=== CLONE AND SELECT PRE-UPGRADE CHECKPOINT ==='
git clone --branch main --single-branch "$REPOSITORY_URL" "$SOURCE_DIR"
cd "$SOURCE_DIR"
git checkout --force -B main "$UPGRADE_FROM_REF"
test -z "$(git status --porcelain)"
printf 'PRE_UPGRADE_HEAD=%s\n' "$(git rev-parse HEAD)"

printf '%s\n' '=== FIRST SOURCE INSTALL ==='
cargo install --path . --locked --root "$INSTALL_ROOT"
test -x "$GUARDIAN_BIN"
assert_legacy_cli_usage "$HOME/guardian-usage-before-update.txt"
BEFORE_UPDATE_SHA256="$(sha256sum "$GUARDIAN_BIN" | awk '{print $1}')"
printf 'INSTALLED_BINARY_BEFORE_UPDATE_SHA256=%s\n' "$BEFORE_UPDATE_SHA256"

# Preserve a representative host-owned configuration sentinel across package
# removal. Guardian must not manage or delete user configuration on uninstall.
install -d -m 700 "$CONFIG_DIR"
printf '%s\n' 'preserve-user-configuration' > "$CONFIG_DIR/uninstall-sentinel"
chmod 600 "$CONFIG_DIR/uninstall-sentinel"
SENTINEL_SHA256="$(sha256sum "$CONFIG_DIR/uninstall-sentinel" | awk '{print $1}')"

printf '%s\n' '=== FAST-FORWARD SOURCE UPDATE ==='
git fetch --no-tags origin "$UPGRADE_TO_REF"
UPGRADE_TARGET_SHA="$(git rev-parse FETCH_HEAD)"
REMOTE_UPGRADE_TARGET="$(git ls-remote origin "$UPGRADE_TO_REF" | awk '{print $1}')"
if [[ -z "$REMOTE_UPGRADE_TARGET" || "$UPGRADE_TARGET_SHA" != "$REMOTE_UPGRADE_TARGET" ]]; then
  echo "ERROR: fetched upgrade target does not match the observed remote ref (target=$UPGRADE_TO_REF fetched=$UPGRADE_TARGET_SHA remote=$REMOTE_UPGRADE_TARGET)" >&2
  exit 1
fi
git merge-base --is-ancestor "$UPGRADE_FROM_REF" "$UPGRADE_TARGET_SHA"
git merge --ff-only "$UPGRADE_TARGET_SHA"
UPDATED_HEAD="$(git rev-parse HEAD)"
if [[ "$UPDATED_HEAD" != "$REMOTE_UPGRADE_TARGET" ]]; then
  echo "ERROR: update did not reach the observed upgrade target (local=$UPDATED_HEAD remote=$REMOTE_UPGRADE_TARGET)" >&2
  exit 1
fi
CHANGED_PACKAGE_PATHS="$(git diff --name-only "$UPGRADE_FROM_REF"..HEAD -- src Cargo.toml Cargo.lock)"
if [[ -z "$CHANGED_PACKAGE_PATHS" ]]; then
  echo 'ERROR: upgrade fixture contains no source or package/lockfile change; update test would be non-representative' >&2
  exit 1
fi
printf 'UPDATED_HEAD=%s\n' "$UPDATED_HEAD"
printf 'UPDATED_PACKAGE_PATHS:\n%s\n' "$CHANGED_PACKAGE_PATHS"

printf '%s\n' '=== REINSTALL UPDATED SOURCE ==='
cargo install --path . --locked --root "$INSTALL_ROOT" --force
test -x "$GUARDIAN_BIN"
assert_cli_help "$HOME/guardian-usage-after-update.txt"
AFTER_UPDATE_SHA256="$(sha256sum "$GUARDIAN_BIN" | awk '{print $1}')"
printf 'INSTALLED_BINARY_AFTER_UPDATE_SHA256=%s\n' "$AFTER_UPDATE_SHA256"
if [[ "$BEFORE_UPDATE_SHA256" == "$AFTER_UPDATE_SHA256" ]]; then
  echo 'ERROR: installed executable did not change after the source update' >&2
  exit 1
fi

test -z "$(git status --porcelain)"

printf '%s\n' '=== PACKAGE REMOVAL ==='
cargo uninstall --root "$INSTALL_ROOT" syntra-guardian
if [[ -e "$GUARDIAN_BIN" ]]; then
  echo 'ERROR: guardian executable remains after cargo uninstall' >&2
  exit 1
fi
INSTALLED_PACKAGES="$(cargo install --list --root "$INSTALL_ROOT")"
if grep -q '^syntra-guardian ' <<<"$INSTALLED_PACKAGES"; then
  echo 'ERROR: Cargo still lists syntra-guardian as installed' >&2
  exit 1
fi
# Removal must leave the source checkout and host-owned configuration intact.
test -d "$SOURCE_DIR/.git"
test -f "$CONFIG_DIR/uninstall-sentinel"
test "$(stat -c '%a' "$CONFIG_DIR")" = 700
test "$(stat -c '%a' "$CONFIG_DIR/uninstall-sentinel")" = 600
test "$(sha256sum "$CONFIG_DIR/uninstall-sentinel" | awk '{print $1}')" = "$SENTINEL_SHA256"
test "$(git -C "$SOURCE_DIR" rev-parse HEAD)" = "$UPDATED_HEAD"

printf '%s\n' 'DEBIAN13_SOURCE_INSTALL=PASS'
printf '%s\n' 'DEBIAN13_FAST_FORWARD_UPDATE=PASS'
printf '%s\n' 'DEBIAN13_BINARY_REPLACEMENT=PASS'
printf '%s\n' 'DEBIAN13_PACKAGE_REMOVAL=PASS'
printf '%s\n' 'DEBIAN13_SOURCE_PRESERVATION=PASS'
printf '%s\n' 'DEBIAN13_USER_CONFIG_PRESERVATION=PASS'
