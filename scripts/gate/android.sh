#!/usr/bin/env bash
# The portable core (design, terms, words, choices, screens) checked for Android, so nothing in it ties it to a
# desktop. The target is added to the pinned toolchain if missing: offline once it is there.
set -euo pipefail
# A check of the core crates alone, never `ui`, so it takes a small share beside any build.
export CHATKORD_RUN_GB=6
# shellcheck source=../../protocol/scripts/cargo/guarded.sh
. "$(dirname "$0")/../../protocol/scripts/cargo/guarded.sh" "$@"
cd "$(dirname "$0")/../.."
rustup target add aarch64-linux-android
cd client
cargo check --locked -p design -p terms -p words -p choices -p screens --target aarch64-linux-android
