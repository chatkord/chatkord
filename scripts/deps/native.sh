#!/usr/bin/env bash
# What a cargo call in client/ needs first, made only when its recipe changed: the pinned engine crates with
# patches/webrtc applied (the client's [patch] points at the result), and FFmpeg. Run by the gate and by the pre-commit
# clippy before either calls cargo.
#
# Usage: scripts/deps/native.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
ffmpeg=scripts/deps/ffmpeg.sh
case "$(uname -s)" in
MINGW* | MSYS*)
  ffmpeg=scripts/deps/ffmpeg-windows.sh
  # Windows builds Skia from source, whose archive holds symlinks: only an administrator or Developer Mode makes them.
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
mkdir -p build/deps
# Trees share one build/deps by a link: one builds it while the others wait, then find it current.
exec 9> build/deps/.lock
flock 9
if [[ "$(cat build/deps/.recipe 2> /dev/null)" != "$("$ffmpeg" --recipe)" ]]; then
  "$ffmpeg" > /dev/null
fi
flock -u 9
# FFmpeg's static libraries are bundled into ffmpeg-sys-next's rlib, which cargo does not rebuild when they change,
# so each tree's client drops it once after any build of them. `clean -p` drops one profile: the release window keeps
# its own.
mkdir -p client/target
if ! cmp -s build/deps/.recipe client/target/.ffmpeg-linked; then
  (cd client && cargo clean -p ffmpeg-sys-next && cargo clean --release -p ffmpeg-sys-next)
  cp build/deps/.recipe client/target/.ffmpeg-linked
fi
