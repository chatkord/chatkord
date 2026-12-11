#!/usr/bin/env bash
# The `sqlite3` shell the server test image carries (scripts/test-image.sh), built from SQLite's own source in the
# builder so the image needs no package manager, at build/sqlite3. The release and the year it is filed under and the SHA3-256 of its source are
# chatkord-tools' pins.toml's `[sqlite]` table, which the server's tests hold equal to the SQLite it bundles; the
# source is downloaded from sqlite.org and refused unless it is that checksum. An unchanged pin is a cache hit, and
# the source is kept in build/sqlite-src, which CI caches. In the builder, from the repository root.
#
# Usage: scripts/test-sqlite.sh
set -euo pipefail
(( $# == 0 )) || { echo "usage: test-sqlite.sh" >&2; exit 2; }
cd "$(dirname "$0")/.."
pins=$(python3 -I tools/gate/pins.py list sqlite)
version=$(awk '$1 == "version" { print $2 }' <<< "$pins")
year=$(awk '$1 == "year" { print $2 }' <<< "$pins")
sha3=$(awk '$1 == "sha3_256" { print $2 }' <<< "$pins")
[[ "$version" =~ ^3\.[0-9]+\.[0-9]+$ && "$year" =~ ^[0-9]{4}$ && "$sha3" =~ ^[0-9a-f]{64}$ ]] || { echo "FAIL: tools/pins.toml pins no SQLite release" >&2; exit 1; }
IFS=. read -r major minor patch <<< "$version"
number=$(printf '%d%02d%02d00' "$major" "$minor" "$patch")
mkdir -p build build/sqlite-src
[[ ! -x build/sqlite3 || "$(cat build/sqlite3.version 2> /dev/null)" != "$version" ]] || exit 0
archive="build/sqlite-src/sqlite-autoconf-$number.tar.gz"
if [[ ! -f "$archive" ]]; then
  curl -fsSL -o "$archive.part" "https://sqlite.org/$year/sqlite-autoconf-$number.tar.gz" ||
    { rm -f "$archive.part"; echo "FAIL: sqlite.org has no source for SQLite $version" >&2; exit 1; }
  [[ "$(python3 -I -c 'import hashlib,sys; print(hashlib.sha3_256(open(sys.argv[1], "rb").read()).hexdigest())' "$archive.part")" == "$sha3" ]] ||
    { rm -f "$archive.part"; echo "FAIL: SQLite $version's source is not the SHA3-256 tools/pins.toml pins" >&2; exit 1; }
  mv "$archive.part" "$archive"
fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
tar -xzf "$archive" -C "$work"
src="$work/sqlite-autoconf-$number"
# Single-threaded and without loadable extensions: a shell for one statement at a time, libc and libm only.
gcc -O2 -DSQLITE_THREADSAFE=0 -DSQLITE_OMIT_LOAD_EXTENSION -o build/sqlite3 "$src/shell.c" "$src/sqlite3.c" -lm
echo "$version" > build/sqlite3.version
