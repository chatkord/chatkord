#!/usr/bin/env bash
# The gate (`mise run gate`): the fast checks, the native dependencies, then every
# workspace. The fuzz targets' lint and the shaders run in the builder image, as CI runs them; the client's run
# on this machine, whose hardware its lab tests need. A tool that is absent fails the gate; nothing here reports a pass
# it did not earn. A pass on a clean tree is recorded by its tree's id with what it left out
# (tools/gate/record.py), for the next gate and for a push.
set -euo pipefail
# shellcheck source=../../tools/cargo/guarded.sh
. "$(dirname "$0")/../../tools/cargo/guarded.sh" "$@"
cd "$(dirname "$0")/../.."
# A reference image is written instead of compared while UPDATE_REFS is set, so every such test would pass.
[[ -z "${UPDATE_REFS+set}" ]] || { echo "FAIL: UPDATE_REFS is set, so the reference images would be written, not compared" >&2; exit 1; }
case "$(uname -s)" in MINGW* | MSYS*) windows=1; system=windows ;; *) windows=0; system=linux ;; esac
in_builder="${CHATKORD_IN_BUILDER:-}"

if (( ! windows )) && [[ -z "$in_builder" ]]; then
  command -v ld.lld > /dev/null || { echo "FAIL: ld.lld is required (the client's linker)" >&2; exit 1; }
fi
# In the builder already (CI), a stage runs here; elsewhere it runs in the builder. On Windows that is Podman's machine,
# another machine, which sizes the jobs a person did not set.
builder() {
  if [[ -n "$in_builder" ]]; then
    "$@"
  elif (( windows )); then
    # shellcheck disable=SC2086  # a word list of names
    (unset ${CHATKORD_BUDGET_JOBS:-}; scripts/ci/builder.sh run "$@")
  else
    scripts/ci/builder.sh run "$@"
  fi
}

started=$SECONDS
all=0; keep=0
for arg in "$@"; do
  case "$arg" in --all) all=1 ;; --keep-going) keep=1 ;; *) echo "usage: gate.sh [--all] [--keep-going]"; exit 2 ;; esac
done
# --keep-going: each step runs though one before it failed, every failure is named at the end, and nothing is recorded.
failed=()
step() { if (( keep )); then "$@" || failed+=("$*"); else "$@"; fi; }
(( keep )) && export GATE_KEEP_GOING=1
bash tools/gate/pinned.sh
# shellcheck source=../../tools/find-python.sh
. tools/find-python.sh
[[ -n "${PYTHON:-}" ]] || { echo "FAIL: no Python $PYTHON_FLOOR+" >&2; exit 1; }
clean_tree() { [[ -z "$(git status --porcelain)" ]] && git rev-parse 'HEAD^{tree}'; }
tree="$(clean_tree || true)"
# What to run: every workspace, those CI's change reaches (GATE_WORKSPACES), or those the change since the nearest
# commit whose tree passed whole on this system reaches (CI's own rule), so an unreached workspace stands on that pass.
left=(); base=-
[[ -n "${NEXTEST_PROFILE:-}" ]] && left+=("the tests as profile $NEXTEST_PROFILE runs them")
if [[ -n "${GATE_WORKSPACES+set}" ]]; then
  left+=("every workspace but: ${GATE_WORKSPACES:-none}")
elif (( ! all )); then
  commit="$($PYTHON -I tools/gate/record.py base "$system")"
  if [[ -n "$commit" ]]; then
    GATE_WORKSPACES="$($PYTHON -I scripts/ci/changes.py "$commit")"; export GATE_WORKSPACES
    base="$(git rev-parse "$commit^{tree}")"
    echo "gate: ${commit:0:12} passed; this change reaches: ${GATE_WORKSPACES:-no workspace}"
  fi
fi

# What this run says it did not prove (the private terms not read, a test skipped or retried) is recorded with the pass.
$PYTHON -I tools/gate/record.py begin
if [[ -n "${GATE_SKIP_FAST:-}" ]]; then
  [[ -n "${CI:-}" ]] || { echo "FAIL: GATE_SKIP_FAST is CI's alone (its lint job runs gate:fast); unset it" >&2; exit 1; }
  echo "gate: gate:fast skipped (GATE_SKIP_FAST: CI's lint job runs it once)"
  left+=("gate:fast (GATE_SKIP_FAST)")
elif (( keep )); then step mise run --continue-on-error gate:fast; else mise run gate:fast; fi

# The native dependencies whose recipes changed, before any cargo call in client/.
scripts/deps/native.sh
# Windows finds the FFmpeg DLLs on PATH (cargo adds only directories inside target/), named /d/... as a drive's colon
# would split it.
(( windows )) && PATH="$(cygpath -u "$PWD")/build/deps/bin:$PATH"

# Every workspace, or those CI's change reaches (GATE_WORKSPACES, scripts/ci/changes.py).
workspaces=" ${GATE_WORKSPACES-$($PYTHON -I scripts/ci/changes.py --all)} "
wanted() { [[ "$workspaces" == *" $1 "* ]]; }
if [[ -n "${GATE_NO_CONTAINERS:-}" ]]; then
  echo "gate: the shaders and the fuzz targets' lint skipped (GATE_NO_CONTAINERS: the builder cannot run here)"
  left+=("the shaders, the fuzz targets' lint and the client's server and lab tests (GATE_NO_CONTAINERS)")
else
  if wanted client; then step builder scripts/gate/shaders.sh; else echo "gate: the shaders not reached by this change, skipped"; fi
  if wanted fuzz; then step builder scripts/gate/fuzz-lint.sh; else echo "gate: fuzz not reached by this change, skipped"; fi
  # Windows builds the client for Windows; the builder lints its Linux code too, so a commit made here is gated whole
  # but for what needs a Linux machine's hardware (VA-API, PipeWire, a GPU), which that machine's gate runs.
  if (( windows )) && wanted client; then
    step builder bash -c 'cd client && cargo clippy --locked --workspace --all-targets -- -D warnings'
    echo "gate: the client's tests on Linux's hardware are left to a Linux machine's gate"
  fi
fi
# The portable core for Android compiles, so it is here, after the native dependencies, not in gate:fast.
if wanted client; then step mise run gate:android; fi
if wanted client; then step scripts/gate/workspace.sh client; else echo "gate: client not reached by this change, skipped"; fi

# Recorded only for the tree it ran on from start to end: a commit made meanwhile is not what it tested.
if (( ${#failed[@]} )); then
  echo "GATE: FAIL, ${#failed[@]} step(s), not recorded ($(( SECONDS - started )) s):" >&2
  printf '  %s\n' "${failed[@]}" >&2
  exit 1
fi
if [[ -n "$tree" && "$(clean_tree || true)" == "$tree" ]]; then
  $PYTHON -I tools/gate/record.py write "$tree" "$system" "$base" "${left[@]}"
  echo "GATE: pass, tree $tree, recorded${left[*]:+, leaving out: ${left[*]}} ($(( SECONDS - started )) s)"
else
  echo "GATE: pass, but the tree was not clean or moved while it ran, so not recorded for a push ($(( SECONDS - started )) s)"
fi
