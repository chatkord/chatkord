#!/usr/bin/env bash
# The one nextest invocation of a workspace: the gate's, a writer's and the landing's, so every run compiles the same
# selection (cargo unifies features over the selected packages, and a different set builds every dependency again).
# Packages only narrow which tests run, by filterset; the compiled selection is always `--workspace`.
# NEXTEST_DRY=1 prints the command instead of running it.
#
# Usage: scripts/gate/nextest.sh DIR [PACKAGE...] [NEXTEST_ARGS...]
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd -P)"
dir="${1:?usage: nextest.sh DIR [PACKAGE...] [NEXTEST_ARGS...]}"; shift
packages=()
while (( $# )) && [[ "$1" != -* ]]; do packages+=("$1"); shift; done
[[ "${1-}" != -- ]] || shift
# A caller's own filterset narrows further, so it joins the one expression: two -E would be one or the other.
rest=(); asked=""
while (( $# )); do
  if [[ "$1" == -E ]]; then asked="${2:?-E needs a filterset}"; shift 2; else rest+=("$1"); shift; fi
done
# The client's tests that start a server run it from the image a setup script builds (client/.config/nextest.toml). A
# machine that cannot run Linux containers sets GATE_NO_CONTAINERS, and those tests (and the lab ones, which may start
# one too) are left out.
expr=""
if [[ "$dir" == client && -n "${GATE_NO_CONTAINERS:-}" ]]; then
  expr='not (group(server) | group(lab))'
  echo "gate: the client's tests that start a server or need hardware skipped (GATE_NO_CONTAINERS)"
fi
if (( ${#packages[@]} )); then
  picked=""
  for p in "${packages[@]}"; do picked+="${picked:+ | }package($p)"; done
  expr="($picked)${expr:+ & $expr}"
fi
[[ -z "$asked" ]] || expr="${expr:+$expr & }($asked)"
filter=()
[[ -z "$expr" ]] || filter=(-E "$expr")
[[ -z "${GATE_KEEP_GOING:-}" ]] || filter+=(--no-fail-fast)
# Behind its `gate:` prefix the path is not one Git Bash converts, so on Windows nextest is given its native form.
config="$root/scripts/gate/nextest.toml"
if command -v cygpath > /dev/null; then config="$(cygpath -m "$config")"; fi
cmd=(cargo nextest run --locked --workspace --build-jobs "${GATE_BUILD_JOBS:-$(nproc)}" --profile "${NEXTEST_PROFILE:-lab}"
  --no-tests=warn --tool-config-file "gate:$config" "${filter[@]}" "${rest[@]}")
cd "$root/$dir"
# Incremental state is half of a cold build's writes and no gate run reads it, so these runs build without it. Switching
# a target between modes rebuilds its workspace crates, so they keep a target of their own beside the writer's.
env=(CARGO_INCREMENTAL=0 "CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/$dir/target/gate}")
if [[ -n "${NEXTEST_DRY:-}" ]]; then printf '%s\n' "${env[*]} ${cmd[*]}"; else exec env "${env[@]}" "${cmd[@]}"; fi
