#!/usr/bin/env bash
# A rebuilt FFmpeg relinks ffmpeg-sys-next without a cargo clean: the stamp scripts/deps/ffmpeg.sh writes last
# (build/deps/.recipe) is an input its patched build script watches (FFMPEG_STAMP, named by client/.cargo/config.toml),
# so changing it re-runs that script, recompiles the crate and relinks the binaries that hold it -- each target
# keeping its own fingerprint, so client/target and client/target/gate alike. This builds the crate in a target of its
# own, changes the stamp as a rebuild writes it, and asks cargo again: the crate must compile anew. It fails on a tree
# whose ffmpeg-sys-next does not watch the stamp, where cargo answers Fresh.
#
# Usage: mise run test:relink   (needs the native dependencies, which build FFmpeg: scripts/deps/native.sh)
set -euo pipefail
# shellcheck source=../../tools/cargo/guarded.sh
. "$(dirname "$0")/../../tools/cargo/guarded.sh" "$@"
cd "$(dirname "$0")/../.."
stamp=build/deps/.recipe
[[ -f $stamp ]] || { echo "FAIL: $stamp is not there; run scripts/deps/native.sh first" >&2; exit 1; }
scratch=$(mktemp -d)
logs=$(mktemp -d)
saved=$(mktemp)
# The stamp goes back whole, its mtime and all, so the build after the test finds it as it was.
trap 'rm -rf "$scratch" "$logs"; cp -p "$saved" "$stamp"; rm -f "$saved"' EXIT
cp -p "$stamp" "$saved"
build() { (cd client && CARGO_TARGET_DIR="$scratch" cargo build -p ffmpeg-sys-next); }
build > "$logs/first.log" 2>&1
grep -q 'Compiling ffmpeg-sys-next' "$logs/first.log" ||
  { echo "FAIL: the first build did not compile the crate: $(tail -n 1 "$logs/first.log")" >&2; exit 1; }
# The change a rebuilt FFmpeg brings: the stamp, as ffmpeg.sh's last line writes it.
printf 'relink test %s\n' "$(date +%s)" >> "$stamp"
build > "$logs/second.log" 2>&1
grep -q 'Compiling ffmpeg-sys-next' "$logs/second.log" || {
  echo "FAIL: the stamp changed and the crate still stood fresh: it does not watch the stamp" >&2
  tail -n 2 "$logs/second.log" >&2
  exit 1
}
echo "relink test: the stamp is an input; a changed one recompiles ffmpeg-sys-next"