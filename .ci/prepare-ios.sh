#!/bin/bash
# Prepares an EAS macOS worker to build the game for an iPhone:
#   bash .ci/prepare-ios.sh
# It clones Exact at EXACT2_COMMIT to ../expo/exact-arcade-empire, the path exact.mjs expects,
# installs the pinned Rust toolchain and the Hermes bundles, and fetches every locked crate
# of Exact and of the game, because Exact builds offline.
# Adapted from "Native CI preparation" in Exact's docs/reference.md.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
triple=aarch64-apple-ios

EXACT="$ROOT/../expo/exact-arcade-empire"
ref=$(tr -d '[:space:]' < "$ROOT/EXACT2_COMMIT")
mkdir -p "$(dirname "$EXACT")"
git clone --quiet --filter=blob:none --no-checkout https://github.com/expo/exact.git "$EXACT"
git -C "$EXACT" checkout --quiet --detach "$ref"
bun install --frozen-lockfile --cwd "$EXACT"

if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/exact-rustup.sh
  sh /tmp/exact-rustup.sh -y --profile minimal --default-toolchain none --no-modify-path
fi
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
pin=$(bun -e 'console.log(Bun.TOML.parse(await Bun.file(process.argv[1]).text()).toolchain.channel)' "$EXACT/rust-toolchain.toml")
rustup toolchain install "$pin" --profile minimal --target "$triple"

attempt=1
delay=10
until cargo +"$pin" run --locked --manifest-path "$EXACT/vendor/ibex/crates/hermes-lean-sys-installer/Cargo.toml" -- --target "$triple"; do
  if [ "$attempt" -ge 4 ]; then
    echo "Hermes installation failed after $attempt attempts." >&2
    exit 1
  fi
  echo "Hermes installation attempt $attempt failed; retrying in ${delay}s." >&2
  sleep "$delay"
  attempt=$((attempt + 1))
  delay=$((delay * 2))
done
cargo +"$pin" fetch --locked --manifest-path "$EXACT/Cargo.toml"
# The game's own graph has crates that Exact's root lock does not name, such as glam.
# `lock` fetches them against Exact's game lock. It writes no lock file for this game.
(cd "$ROOT" && EXACT="$EXACT" RUSTUP_TOOLCHAIN="$pin" bun exact.mjs lock)

bun "$EXACT/scripts/exact.mjs" setup --check --platform ios --device

if command -v set-env >/dev/null; then
  set-env EXACT "$EXACT"
  set-env PATH "$PATH"
fi
