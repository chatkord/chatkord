# shellcheck shell=bash
# How a script takes a published file it then checks by its digest; sourced.

download () {  # download <file> <url>: GitHub's release assets fail a request now and then (HTTP 618 on 2026-12-01), so
  # any failure is tried again; written beside the target and renamed once whole, so a cut-off run leaves no partial
  local part
  part="$(mktemp "$1.XXXXXX")"
  if curl -sSfL --retry 3 --retry-all-errors -o "$part" "$2"; then mv -f "$part" "$1"; else rm -f "$part"; return 1; fi
}
