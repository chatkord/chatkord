#!/usr/bin/env bash
# The pre-commit hook's two rules, on a scratch tree whose checks and builder are stand-ins that say what ran: a commit
# the cheap checks refuse starts no lint (lefthook.yml, run by lefthook itself), and a hook never builds the builder image.
set -euo pipefail
real="$(cd "$(dirname "$0")/../.." && pwd)"
scratch="$(mktemp -d)"
# The Python stand-ins name the scratch tree as a native Python on Windows reads it; bash keeps its own form for PATH.
py_scratch="$scratch"
if command -v cygpath > /dev/null; then py_scratch="$(cygpath -m "$scratch")"; fi
trap 'rm -rf "$scratch"' EXIT
# A hook runs with the committing repository's variables set; the scratch repositories below must not inherit them.
while read -r name; do unset "$name"; done < <(git rev-parse --local-env-vars)
fail=0
# The run under test keeps to its own environment: the caller's lefthook and CLIPPY_SINCE variables are cleared.
clean_env() { # sets the array `clean` from the environment at the call
  clean=(-u CLIPPY_SINCE)
  local name
  for name in $(compgen -e); do [[ "$name" == LEFTHOOK* ]] && clean+=(-u "$name"); done
  return 0
}
check() { if [[ "$2" != "$3" ]]; then echo "clippy-touched test: $1: got '$2', wanted '$3'" >&2; fail=1; fi; }

lefthook="$(command -v lefthook)" || { echo "FAIL: no lefthook on PATH (mise.toml pins it)" >&2; exit 1; }
mkdir -p "$scratch/scripts/gate" "$scratch/scripts/ci" "$scratch/tools/gate" "$scratch/tools/privacy" "$scratch/tools/cargo" "$scratch/ran" "$scratch/bin"
cp "$real/scripts/gate/clippy-touched.sh" "$scratch/scripts/gate/"
cp "$real/tools/find-python.sh" "$scratch/tools/"
ran() { echo "echo \"\$*\" > \"$scratch/ran/$1\""; }
printf '#!/usr/bin/env bash\n%s\n[[ -z "${PINNED_FAILS:-}" ]]\n' "$(ran pinned)" > "$scratch/tools/gate/pinned.sh"
printf '#!/usr/bin/env bash\n%s\n[[ -z "${PRIVACY_FAILS:-}" ]]\n' "$(ran privacy)" > "$scratch/tools/privacy/run.sh"
echo ':' > "$scratch/tools/cargo/guarded.sh"
printf 'print("fuzz --workspace")\n' > "$scratch/scripts/gate/clippy_touched.py"
printf '#!/usr/bin/env bash\ncase "$1" in exists) [[ -n "${IMAGE:-}" ]] ;; *) %s ;; esac\n' "$(ran builder)" > "$scratch/scripts/ci/builder.sh"
printf '#!/usr/bin/env bash\n:\n' > "$scratch/scripts/gate/fuzz-lint.sh"
# The lines are listed through the stand-in script: it leaves its own mark when it runs.
printf 'open(%s, "w").write("x")\nprint("fuzz --workspace")\n' "'$py_scratch/ran/lines'" > "$scratch/scripts/gate/clippy_touched.py"
chmod +x "$scratch"/scripts/ci/builder.sh "$scratch"/scripts/gate/*.sh "$scratch"/tools/gate/* "$scratch"/tools/privacy/run.sh

# A stand-in for record.py is read by `$PYTHON -I`, so it is Python too.
printf 'import pathlib, sys\npathlib.Path(%s).write_text(" ".join(sys.argv[1:]))\n' "'$py_scratch/ran/note'" > "$scratch/tools/gate/record.py"

attempt() { # env..., prints "status marks"
  rm -f "$scratch"/ran/*
  local status=0 clean
  clean_env
  env "${clean[@]}" "$@" bash "$scratch/scripts/gate/clippy-touched.sh" > /dev/null 2>&1 || status=$?
  echo "$status $(cd "$scratch/ran" && ls | tr '\n' ' ')"
}
check "without an image the fuzz lint is skipped and noted" "$(attempt)" "0 lines note "
check "with the image the fuzz lint runs in it" "$(attempt IMAGE=1)" "0 builder lines "

# The hook itself: lefthook.yml's pre-commit over a staged file, gate:fast and the clippy as stand-ins.
hook="$scratch/hook"
mkdir -p "$hook/tools/gate" "$hook/tools/privacy" "$hook/scripts/gate"
cp "$real/lefthook.yml" "$hook/"
cp "$scratch/tools/gate/pinned.sh" "$hook/tools/gate/"
cp "$scratch/tools/privacy/run.sh" "$hook/tools/privacy/"
printf '#!/usr/bin/env bash\n%s\n' "$(ran clippy)" > "$hook/scripts/gate/clippy-touched.sh"
printf '#!/usr/bin/env bash\n%s\n[[ -z "${FAST_FAILS:-}" ]]\n' "$(ran fast)" > "$scratch/bin/mise"
chmod +x "$scratch/bin/mise"
git -C "$hook" init --quiet
echo staged > "$hook/file"
git -C "$hook" add file
hooked() { # env..., prints "status marks"
  rm -f "$scratch"/ran/*
  local status=0 clean
  clean_env
  (cd "$hook" && env "${clean[@]}" PATH="$scratch/bin:$PATH" NO_COLOR=1 "$@" "$lefthook" run pre-commit --no-tty > /dev/null 2>&1) || status=$?
  echo "$status $(cd "$scratch/ran" && ls | tr '\n' ' ')"
}
check "the hook runs the guard, then gate:fast, then the clippy" "$(hooked)" "0 clippy fast pinned privacy "
check "pinned refuses before any lint starts" "$(hooked PINNED_FAILS=1)" "1 pinned "
check "privacy refuses before any lint starts" "$(hooked PRIVACY_FAILS=1)" "1 pinned privacy "
check "gate:fast refuses before any lint starts" "$(hooked FAST_FAILS=1)" "1 fast pinned privacy "
check "the caller's lefthook and CLIPPY_SINCE variables do not reach the hook" \
  "$(export LEFTHOOK_EXCLUDE=clippy CLIPPY_SINCE=nowhere; hooked)" "0 clippy fast pinned privacy "
exit "$fail"
