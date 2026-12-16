#!/usr/bin/env bash
# What a cargo call in client/ needs first, made only when its recipe changed: the pinned engine crates with
# patches/webrtc applied and the patched ffmpeg-sys-next (the client's [patch] points at both), FFmpeg, and on Windows
# Skia. Run by the gate, `mise run test:rows` and the pre-commit clippy before each calls cargo; what a cargo run then
# needs of it on PATH is mise's [env].
#
# Usage: scripts/deps/native.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=../../tools/find-python.sh
. tools/find-python.sh
[[ -n "${PYTHON:-}" ]] || { echo "FAIL: no Python $PYTHON_FLOOR+" >&2; exit 1; }
ffmpeg=scripts/deps/ffmpeg.sh
case "$(uname -s)" in
MINGW* | MSYS*)
  ffmpeg=scripts/deps/ffmpeg-windows.sh
  # Windows builds Skia from source, which holds symlinks, and names it by one: only an administrator or Developer Mode
  # makes them.
  probe=$(mktemp -d)
  linked=0
  MSYS=winsymlinks:nativestrict ln -s "$probe" "$probe/link" 2> /dev/null && linked=1
  rm -rf "$probe"
  if (( ! linked )); then
    echo "Turn on Developer Mode (Settings › System › For developers): Skia's source needs symlinks." >&2
    exit 1
  fi
  ;;
esac
scripts/deps/webrtc.sh > /dev/null
scripts/deps/ffmpeg-sys.sh > /dev/null
mkdir -p build/deps
# Trees share one build/deps by a link: one builds it while the others wait, then find it current. The lock is the
# kernel's, which Git Bash has no flock for.
$PYTHON -I scripts/deps/locked.py build/deps/.lock bash -c \
  '[[ "$(cat build/deps/.recipe 2> /dev/null)" == "$("$1" --recipe)" ]] || "$1" > /dev/null' locked "$ffmpeg"
# A rebuilt FFmpeg relinks by itself: the stamp written above is an input ffmpeg-sys-next's patched build script
# watches (FFMPEG_STAMP, named by client/.cargo/config.toml), in whichever target the run uses.
# Skia, made once per machine in the store, is what build/skia names (scripts/deps/native-env.sh). An entry the tree had
# not taken may hold other bytes under the same key, so the tree's skia-bindings unpacks it again.
case "$(uname -s)" in
MINGW* | MSYS*)
  skia=$(scripts/deps/store.sh ensure skia "$(scripts/deps/skia.sh --recipe)" -- scripts/deps/skia.sh)
  if [[ ! -L build/skia || "$(cygpath -m "$(readlink build/skia)")" != "$skia" ]]; then
    rm -f build/skia
    MSYS=winsymlinks:nativestrict ln -s "$skia" build/skia
    (cd client && cargo clean -p skia-bindings && cargo clean --release -p skia-bindings)
  fi
  ;;
esac
