#!/bin/sh
# Print the WebAuthn backend required by the active Rust compiler.
# This selector intentionally does not install dependencies or invoke Cargo.
set -eu

rustc_bin=${RUSTC:-rustc}
if ! version_output=$("$rustc_bin" --version 2>&1); then
    printf '%s\n' "error: unable to query configured Rust compiler '$rustc_bin': $version_output" >&2
    exit 2
fi

# Accept only the stable rustc version form. Fail closed on nightly/dev output.
case "$version_output" in
    "rustc "*) ;;
    *)
        printf '%s\n' "error: unrecognized rustc version output: $version_output" >&2
        exit 2
        ;;
esac

version=${version_output#rustc }
version=${version%% *}
case "$version" in
    *-*)
        printf '%s\n' "error: prerelease/nightly compilers require an explicit reviewed policy: $version" >&2
        exit 2
        ;;
esac

major=${version%%.*}
rest=${version#*.}
minor=${rest%%.*}

case "$major:$minor" in
    *[!0-9:]*|:*|*:)
        printf '%s\n' "error: invalid Rust version: $version" >&2
        exit 2
        ;;
esac

if [ "$major" -ne 1 ]; then
    if [ "$major" -gt 1 ]; then
        printf '%s\n' "backend=rustcrypto"
        exit 0
    fi
    printf '%s\n' "error: Rust 1.88 or newer is required (found $version)" >&2
    exit 1
fi

if [ "$minor" -lt 88 ]; then
    printf '%s\n' "error: Rust 1.88 or newer is required (found $version)" >&2
    exit 1
fi

if [ "$minor" -eq 88 ]; then
    printf '%s\n' "backend=openssl3"
else
    printf '%s\n' "backend=rustcrypto"
fi
