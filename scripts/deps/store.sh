#!/usr/bin/env bash
# The machine's store of built native dependencies, content-addressed by a recipe's digest (scripts/deps/stamp.sh): one
# entry, `<name>-<digest>`, is built once for every tree on the machine, under a lock so two trees never build the same
# one, and read in place. A recipe that changes is a new entry, so a digest change costs one build per machine.
#
# Usage: store.sh ensure NAME DIGEST -- COMMAND...   builds the entry with COMMAND (PREFIX and SRC in its environment)
#                                                    unless it is whole, and prints its path
#        store.sh --self-test
#
# The build is a child of the memory budget (tools/cargo/budget.py), whose jobserver lives in MAKEFLAGS: the command
# gets its environment as it is, and is never given a job count of its own, so every compiler on the machine, this one
# among them, shares one allowance.
set -euo pipefail

STORE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=../../tools/find-python.sh
. "$STORE_DIR/../../tools/find-python.sh"
[[ -n "${PYTHON:-}" ]] || { echo "FAIL: no Python $PYTHON_FLOOR+" >&2; exit 1; }

# One spelling of the path for the asker and the build: MSYS rewrites a path it hands a native program (the lock).
store_root() {
  local root="${CHATKORD_DEPS_STORE:-${XDG_CACHE_HOME:-$HOME/.cache}/chatkord/deps}"
  if command -v cygpath > /dev/null; then cygpath -m "$root"; else echo "$root"; fi
}

# The lock is the kernel's, held by scripts/deps/locked.py around the build: it is let go when its holder ends, however
# it ends, so a build the budget kills never leaves the next ask waiting.
store_ensure() {
  local name="$1" digest="$2" entry
  shift 2
  [[ "${1:-}" == -- ]] && shift
  entry="$(store_root)/$name-$digest"
  if [[ ! -f "$entry/.complete" ]]; then
    mkdir -p "$(store_root)"
    # The scratch is named by the digest's head: Windows' build tools cap a path at 260 characters, and a source tree's
    # own paths, climbed from its build folder, take most of them.
    "$PYTHON" -I "$STORE_DIR/locked.py" "$entry.lock" bash "$STORE_DIR/store.sh" build "$entry" \
      "$(store_root)/$name-${digest:0:16}.src" "$@" || true
    [[ -f "$entry/.complete" ]] || return 1
  fi
  echo "$entry"
}

# Under the lock: the entry is built unless another asker made it whole while this one waited.
store_build() {
  local entry="$1" src="$2" made=0
  shift 2
  [[ -f "$entry/.complete" ]] && return 0
  rm -rf "$entry" "$src"
  mkdir -p "$entry" "$src"
  if PREFIX="$entry" SRC="$src" "$@" >&2; then made=1; fi
  rm -rf "$src"
  if (( made )); then : > "$entry/.complete"; else rm -rf "$entry"; return 1; fi
}

self_test() {
  local scratch fail=0 first second
  scratch="$(mktemp -d)"
  trap 'rm -rf "$scratch"' RETURN
  export CHATKORD_DEPS_STORE="$scratch/store"
  check() { if [[ "$2" != "$3" ]]; then echo "store self-test: wrong answer for $1" >&2; fail=1; fi; }

  # The build runs once whatever asks, gets PREFIX, and the environment of the budget as it was given.
  cat > "$scratch/build.sh" <<'BUILD'
#!/usr/bin/env bash
echo run >> "$PREFIX/../runs"
printf '%s|%s|%s|%s|%s\n' "$MAKEFLAGS" "${CMAKE_BUILD_PARALLEL_LEVEL-unset}" "$#" "$PREFIX" "$SRC" > "$PREFIX/seen"
BUILD
  mkdir -p "$scratch/store"
  export MAKEFLAGS="--jobserver-auth=fifo:$scratch/fifo"
  first="$(store_ensure demo abc -- bash "$scratch/build.sh")"
  second="$(store_ensure demo abc -- bash "$scratch/build.sh")"
  check "an entry is built once" "$(wc -l < "$scratch/store/runs")" 1
  check "the same entry is named again" "$second" "$first"
  check "the build sees the jobserver untouched, no job count of its own, no arguments added and a short scratch" \
    "$(cat "$first/seen")" "--jobserver-auth=fifo:$scratch/fifo|unset|0|$first|$(store_root)/demo-abc.src"
  check "another digest is another entry" "$(store_ensure demo def -- bash "$scratch/build.sh" | xargs basename)" "demo-def"

  # Two trees asking at once build it once.
  rm -f "$scratch/store/runs"
  { store_ensure race r1 -- bash "$scratch/build.sh" > /dev/null & store_ensure race r1 -- bash "$scratch/build.sh" > /dev/null & wait; }
  check "two askers at once build once" "$(wc -l < "$scratch/store/runs")" 1

  # A build that fails leaves no entry that reads as whole, and the next ask builds it again.
  printf '#!/usr/bin/env bash\nexit 1\n' > "$scratch/fail.sh"
  store_ensure broken b1 -- bash "$scratch/fail.sh" > /dev/null 2>&1 || true
  check "a failed build is no entry" "$([[ -e "$scratch/store/broken-b1" ]] && echo left || echo none)" none
  check "and the next ask builds it" "$(store_ensure broken b1 -- bash "$scratch/build.sh" | xargs basename)" "broken-b1"

  # A build killed mid-way, with the ask that runs it, lets go of its lock: the next ask builds the entry and returns.
  printf '#!/usr/bin/env bash\n: > "$PREFIX/../started"\nexec sleep 60\n' > "$scratch/slow.sh"
  set -m
  store_ensure killed k1 -- bash "$scratch/slow.sh" > /dev/null 2>&1 &
  local asker=$!
  set +m
  until [[ -e "$scratch/store/started" ]]; do sleep 0.1; done
  kill -KILL -- "-$asker"
  wait "$asker" 2> /dev/null || true
  check "a killed build lets the next ask proceed" \
    "$(timeout 30 bash "$STORE_DIR/store.sh" ensure killed k1 -- bash "$scratch/build.sh" | xargs basename)" "killed-k1"

  # What a recipe passes to the tools that run in parallel is the budget's: no job count of its own anywhere in a recipe.
  # A recipe's commands run only in a native build, which no test here can run, so this one reads the scripts.
  local own
  own="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && grep -nE '(^|[ (])(make|ninja|cmake|meson|xargs)[^#]* (-j|--parallel)|CMAKE_BUILD_PARALLEL_LEVEL|JOBS=|nproc|MAKEFLAGS=' scripts/deps/*.sh scripts/shaders.sh | grep -v '^scripts/deps/\(store\|stamp\)\.sh:' || true)"
  check "no recipe sets a job count of its own or drops MAKEFLAGS" "$own" ""
  return "$fail"
}

case "${1:-}" in
  ensure) shift; store_ensure "$@" ;;
  build) shift; store_build "$@" ;;
  --self-test) self_test && echo "store self-test: an entry is built once, through the budget's jobserver" ;;
  *) [[ "${BASH_SOURCE[0]}" != "$0" ]] || { echo "usage: store.sh ensure NAME DIGEST -- COMMAND... | --self-test" >&2; exit 2; } ;;
esac
