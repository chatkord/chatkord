#!/usr/bin/env bash
# The oldest glibc the AppImage runs on (Ubuntu 24.04's): every ELF file under a folder is read for the glibc
# versions it needs, a weak need left out (the program runs without it), and one above the floor stops the package,
# naming the file and the version. A need glibc names, not numbers, is read as the release that first had it; one this
# script does not know stops it. Each file's highest need is printed, for the commit that measures it.
#
# Usage: scripts/package/glibc-floor.sh DIR
set -euo pipefail
GLIBC_FLOOR=2.39

dir=${1:?usage: glibc-floor.sh DIR}
over=0
while IFS= read -r -d '' file; do
  readelf -h "$file" > /dev/null 2>&1 || continue
  # GLIBC_ABI_DT_RELR: packed relative relocations, which the loader reads from 2.36 on.
  needs=$(readelf -V --wide "$file" 2>/dev/null |
    awk '/Name: GLIBC_/ && !/Flags: WEAK/ { for (i = 1; i <= NF; i++) if ($i ~ /^GLIBC_/) print substr($i, 7) }' |
    sed 's/^ABI_DT_RELR$/2.36/')
  [[ -n "$needs" ]] || continue
  if grep -qv '^[0-9.]*$' <<< "$needs"; then
    echo "FAIL: ${file#"$dir"/} needs glibc's $(grep -v '^[0-9.]*$' <<< "$needs" | head -n 1), which this floor does not know" >&2
    over=1
    continue
  fi
  highest=$(sort -V <<< "$needs" | tail -n 1)
  echo "${file#"$dir"/}: glibc $highest"
  if [[ "$(printf '%s\n%s\n' "$highest" "$GLIBC_FLOOR" | sort -V | tail -n 1)" != "$GLIBC_FLOOR" ]]; then
    echo "FAIL: ${file#"$dir"/} needs glibc $highest, above the floor $GLIBC_FLOOR" >&2
    over=1
  fi
done < <(find "$dir" -type f -print0 | sort -z)
exit "$over"
