#!/usr/bin/env bash
# A file at a download's final name is always whole: a cut-off transfer leaves neither it nor a temporary beside it.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/bin" "$dir/out"
# shellcheck source=download.sh
. "$here/download.sh"
export PATH="$dir/bin:$PATH"

stand_in() {  # stand_in <exit code> <bytes written>: a curl that writes its -o file in part, then exits
  cat >"$dir/bin/curl" <<SH
#!/usr/bin/env bash
while [[ \$# -gt 0 ]]; do [[ "\$1" == -o ]] && out="\$2"; shift; done
printf '%s' "$2" >"\$out"
exit $1
SH
  chmod +x "$dir/bin/curl"
}

stand_in 18 partial
if download "$dir/out/file.zip" https://example.invalid/file.zip; then
  echo "download test: a failed transfer was reported as done" >&2; exit 1
fi
[[ -z "$(ls -A "$dir/out")" ]] || { echo "download test: a cut-off transfer left $(ls -A "$dir/out")" >&2; exit 1; }

stand_in 0 whole
download "$dir/out/file.zip" https://example.invalid/file.zip
[[ "$(cat "$dir/out/file.zip")" == whole ]] || { echo "download test: the file is not whole" >&2; exit 1; }
[[ "$(ls -A "$dir/out")" == file.zip ]] || { echo "download test: a temporary file stayed behind" >&2; exit 1; }
echo "download test: a file at the final name is whole"
