# shellcheck shell=bash
# A recipe's one digest is the tools' (tools/stamp.sh: each file's name and bytes, then its words), which every recipe
# writes beside what it built and every reader compares. Sourced.
#
# `scripts/deps/stamp.sh --self-test` (run by scripts/gate/rules.sh) asks every recipe for its digest and for what it is
# made of, and computes the digest again here: a recipe that stamps itself another way answers differently.

# shellcheck source=../../tools/stamp.sh
. "$(dirname "${BASH_SOURCE[0]}")/../../tools/stamp.sh"

# What a recipe script defines: `recipe_files` (its files, relative to the tree's root, one a line) and `recipe_words`
# (what else it depends on, a line each), and then `ROOT` set and this sourced, the digest is `recipe`, and
# `recipe_flag "$@"` answers --recipe, --files and --words. A recipe whose files or words fail to be said has no
# digest: `recipe` answers non-zero rather than for what it is not made of.
recipe() {
  local f w fa=() wa=()
  # The producers' failures are not lost to a process substitution, which would leave the digest of what the recipe
  # said before it failed -- a stamp of what it is not made of.
  f=$(cd "$ROOT" && recipe_files) || { echo "stamp: recipe_files failed; no digest" >&2; return 1; }
  w=$(recipe_words) || { echo "stamp: recipe_words failed; no digest" >&2; return 1; }
  if [[ -n $f ]]; then mapfile -t fa <<< "$f"; fi
  if [[ -n $w ]]; then mapfile -t wa <<< "$w"; fi
  (cd "$ROOT" && recipe_digest "${fa[@]}" -- "${wa[@]}")
}

recipe_flag() {
  case "${1:-}" in
    --recipe) recipe; exit 0 ;;
    --files) (cd "$ROOT" && recipe_files); exit 0 ;;
    --words) recipe_words; exit 0 ;;
  esac
}

recipes_self_test() {
  local root recipe files words want got fail=0
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
  check() { if [[ "$2" != "$3" ]]; then echo "stamp self-test: wrong answer for $1" >&2; fail=1; fi; }
  # Every recipe's own answer is the digest of what it says it is made of.
  for recipe in libs ffmpeg ffmpeg-sys glslang dxc webrtc; do
    files="$(cd "$root" && "scripts/deps/$recipe.sh" --files)"
    words="$(cd "$root" && "scripts/deps/$recipe.sh" --words)"
    mapfile -t f <<< "$files"
    mapfile -t w <<< "$words"
    if [[ -z "$words" ]]; then w=(); fi
    got="$(cd "$root" && "scripts/deps/$recipe.sh" --recipe)"
    want="$(cd "$root" && recipe_digest "${f[@]}" -- "${w[@]}")"
    check "$recipe has a whole digest" "${#got}" 64
    check "$recipe stamps its own way" "$got" "$want"
  done
  # A stamp is written and read by shell a build alone runs, which no test here can run without a native build, so its
  # one form is held by reading the scripts: a stream is hashed by digest_stream, never by a `| sha256sum` of its own.
  local own
  own="$(cd "$root" && grep -n '| *sha256sum' scripts/deps/*.sh scripts/shaders.sh | grep -v '^scripts/deps/stamp.sh:' || true)"
  check "no recipe hashes a stream its own way" "$own" ""
  return "$fail"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  set -euo pipefail
  case "${1:-}" in
    --self-test) recipes_self_test && echo "stamp self-test: every recipe is stamped one way" ;;
    *) echo "usage: stamp.sh --self-test" >&2; exit 2 ;;
  esac
fi
