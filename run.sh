#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

# Keep Cargo's registry/cache and build artifacts inside this project.
if [[ -f "$HOME/.cargo/env" ]]; then
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi
export CARGO_HOME="$root/.cargo-home"
export CARGO_TARGET_DIR="$root/target"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"

cargo_bin="$(command -v cargo || true)"
if [[ -z "$cargo_bin" && -x "$HOME/.cargo/bin/cargo" ]]; then
    cargo_bin="$HOME/.cargo/bin/cargo"
fi
if [[ -z "$cargo_bin" ]]; then
    echo "Cargo was not found. Install Rust first, then run this script again." >&2
    exit 1
fi

exec "$cargo_bin" run --quiet --manifest-path "$root/Cargo.toml" -- "$@"
