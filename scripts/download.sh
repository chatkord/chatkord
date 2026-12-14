# shellcheck shell=bash
# How a script takes a published file it then checks by its digest; sourced.

download () {  # download <file> <url>: GitHub's release assets fail a request now and then (HTTP 618 on 2026-12-01),
  # so any failure is tried again; the caller checks the file's digest, which a retry cannot change
  curl -sSfL --retry 3 --retry-all-errors -o "$1" "$2"
}
