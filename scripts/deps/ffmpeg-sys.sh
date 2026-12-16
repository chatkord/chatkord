#!/usr/bin/env bash
# Unpacks the pinned `ffmpeg-sys-next` crate and applies the series in patches/ffmpeg-sys-next, so
# client/Cargo.toml points its [patch] at a tree carrying our own change: the one line that makes the FFmpeg build's
# stamp an input the crate's build reruns on. The published .crate is checked against the SHA-256 stated here; a bump
# changes the version here, the pin in client/Cargo.lock and the series, in one commit, as patches/webrtc's is.
#
# The series is one file per concern, N-<concern>.patch, each a commit of a git repository made in patched/, as
# patches/webrtc's is. To change a patch: unpack, edit, commit as a fixup of its concern's commit, and rewrite the
# file with `git format-patch --no-signature --zero-commit --no-stat --no-numbered -1` (one crate, so no diff mode).
# Usage: scripts/deps/ffmpeg-sys.sh            unpack and patch what is not current
#        scripts/deps/ffmpeg-sys.sh --recipe   the digest of what it builds from, which its .recipe holds
# Output: build/deps-src/ffmpeg-sys-next/patched (the crate, patched) and its download cache
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=../download.sh
. "$ROOT/scripts/download.sh"
OUT=${OUT:-$ROOT/build/deps-src/ffmpeg-sys-next}
# The version client/Cargo.lock pins with "=", and the SHA-256 of the published .crate.
VERSION=9.1.1
SHA256=226c264da7fce6bd034bfc0b20f87ce4ecc97b3294c407503557910c05e43588
# shellcheck source=stamp.sh
. "$ROOT/scripts/deps/stamp.sh"
# One identity and one date for the commits made here, as patches/webrtc's are, so the tree is the same everywhere.
export GIT_AUTHOR_NAME=Chatkord GIT_AUTHOR_EMAIL=noreply@example.invalid GIT_COMMITTER_NAME=Chatkord GIT_COMMITTER_EMAIL=noreply@example.invalid
export GIT_AUTHOR_DATE="2026-01-01T00:00:00+0000" GIT_COMMITTER_DATE="2026-01-01T00:00:00+0000"
# The series in its numbered order, which a glob breaks from the tenth patch on (10- sorts before 2-).
ordered() { printf '%s\n' "$1"/*.patch | sort -V; }
recipe_files() { echo scripts/deps/ffmpeg-sys.sh; ordered patches/ffmpeg-sys-next; }
recipe_words() { :; }
recipe_flag "$@"
g() { git -c core.autocrlf=false -c core.safecrlf=false -c core.hooksPath=/dev/null -c commit.gpgsign=false -C "$1" "${@:2}"; }

recipe=$(recipe)
[ "$(cat "$OUT/.recipe" 2>/dev/null)" = "$recipe" ] && { echo "ffmpeg-sys-next patched sources are current"; exit 0; }

# Unpacked and patched beside the tree in use and swapped in whole, so a run cut short leaves it, or none, never a
# half that cargo reads.
next=$OUT/next
rm -rf "$next"
mkdir -p "$next/patched" "$OUT/download"
file=$OUT/download/ffmpeg-sys-next-$VERSION.crate
[ -f "$file" ] || download "$file" "https://static.crates.io/crates/ffmpeg-sys-next/ffmpeg-sys-next-$VERSION.crate"
[ "$(sha256sum "$file" | cut -d' ' -f1)" = "$SHA256" ] || { echo "FAIL: ffmpeg-sys-next $VERSION is not the published crate" >&2; exit 1; }
# On stdin: GNU tar reads a Windows drive (`D:`) in an archive's name as a remote host.
tar -xzf - -C "$next/patched" --strip-components=1 < "$file"
# The pristine crate is the repository's first commit and each patch one more; `am` applies without fuzz.
git -c init.defaultBranch=main init -q "$next/patched"
g "$next/patched" add -A -f && g "$next/patched" commit -q -m base
while IFS= read -r p; do
  g "$next/patched" am -q --no-gpg-sign "$p" || { echo "FAIL: $(basename "$p") does not apply to the pinned crate" >&2; exit 1; }
done < <(ordered "$ROOT/patches/ffmpeg-sys-next")
rm -rf "$OUT/patched" && mv "$next/patched" "$OUT/" && rmdir "$next"
echo "$recipe" > "$OUT/.recipe"
echo "ffmpeg-sys-next $VERSION patched into $OUT/patched"