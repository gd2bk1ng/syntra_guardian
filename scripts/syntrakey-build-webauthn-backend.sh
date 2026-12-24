#!/bin/sh
# Build/test the isolated SyntraKey WebAuthn dependency package selected by rustc.
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
selection=$(sh "$repo_root/scripts/syntrakey-select-webauthn-backend.sh")
case "$selection" in
    backend=openssl3)
        manifest="$repo_root/syntrakey/backends/openssl3/Cargo.toml"
        ;;
    backend=rustcrypto)
        manifest="$repo_root/syntrakey/backends/rustcrypto/Cargo.toml"
        ;;
    *)
        printf '%s\n' "error: selector returned an unsupported backend result" >&2
        exit 2
        ;;
esac

if [ "$#" -eq 0 ]; then
    set -- check
fi

printf '%s\n' "SyntraKey selected $selection"
exec cargo --manifest-path "$manifest" "$@"
