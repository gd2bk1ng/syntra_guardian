#!/bin/sh
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
selector="$repo_root/scripts/syntrakey-select-webauthn-backend.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM

make_rustc() {
    version=$1
    path=$2
    cat > "$path" <<EOF
#!/bin/sh
printf '%s\\n' '$version'
EOF
    chmod +x "$path"
}

expect_backend() {
    version=$1
    expected=$2
    make_rustc "$version" "$tmp/rustc"
    actual=$(RUSTC="$tmp/rustc" sh "$selector")
    [ "$actual" = "backend=$expected" ] || {
        printf 'FAIL: %s expected %s, got %s\\n' "$version" "$expected" "$actual" >&2
        exit 1
    }
}

expect_rejected() {
    version=$1
    make_rustc "$version" "$tmp/rustc"
    if RUSTC="$tmp/rustc" sh "$selector" >/dev/null 2>&1; then
        printf 'FAIL: %s should have been rejected\\n' "$version" >&2
        exit 1
    fi
}

expect_backend "rustc 1.88.0 (stable)" openssl3
expect_backend "rustc 1.88.9 (stable)" openssl3
expect_backend "rustc 1.89.0 (stable)" rustcrypto
expect_backend "rustc 1.95.1 (stable)" rustcrypto
expect_rejected "rustc 1.87.9 (stable)"
expect_rejected "rustc 1.89.0-nightly (nightly)"
expect_rejected "unexpected compiler output"

printf '%s\\n' "PASS: SyntraKey WebAuthn backend selector cases"
