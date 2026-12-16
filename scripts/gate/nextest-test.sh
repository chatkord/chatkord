#!/usr/bin/env bash
# Every nextest run of the client compiles one selection: two crate lists differ only in the filterset, never in the
# packages, features or profile cargo is given; and a writer's run (test:rows) readies and finds the native dependencies
# as the gate's does.
set -euo pipefail
nextest="$(dirname "$0")/nextest.sh"
run() { NEXTEST_DRY=1 GATE_NO_CONTAINERS="" bash "$nextest" client "$@"; }
strip() { sed -E 's/ -E .*//'; }
one="$(run chat | strip)"
two="$(run ui screens | strip)"
none="$(run | strip)"
[[ "$one" == "$two" && "$one" == "$none" ]] || { echo "nextest test: the runs differ: '$one' '$two' '$none'" >&2; exit 1; }
[[ "$one" == *" --workspace "* ]] || { echo "nextest test: not --workspace: $one" >&2; exit 1; }
[[ "$(run ui screens)" == *"-E (package(ui) | package(screens))"* ]] || { echo "nextest test: filterset missing" >&2; exit 1; }
[[ "$(run chat -E 'test(x)')" == *"-E (package(chat)) & (test(x))"* ]] || { echo "nextest test: a caller's filterset not joined" >&2; exit 1; }
# Gate runs build without incremental state, in a target of their own: a switch of mode in the writer's target would rebuild it.
[[ "$one" == "CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="*"/client/target/gate cargo nextest "* ]] || { echo "nextest test: not off, or not its own target: $one" >&2; exit 1; }
# The tool config's path is absolute to nextest itself, which on Windows reads no MSYS path.
config="$(grep -o -- '--tool-config-file gate:[^ ]*' <<<"$one")"; config="${config#*gate:}"
if command -v cygpath > /dev/null; then want="$(cygpath -m "$config")"; else want="$config"; fi
[[ "$config" == /* || "$config" == [A-Za-z]:/* ]] && [[ "$config" == "$want" ]] ||
  { echo "nextest test: the tool config is not a path nextest reads: $config" >&2; exit 1; }
# A writer's run readies what the gate readies first: the native dependencies, then the one nextest command.
rows="$(CHATKORD_BUDGET=1 NEXTEST_DRY=1 GATE_NO_CONTAINERS="" bash "$(dirname "$0")/test-rows.sh" chat)"
[[ "$(head -n 1 <<<"$rows")" == scripts/deps/native.sh && "$(tail -n 1 <<<"$rows")" == "$(run chat)" ]] ||
  { echo "nextest test: test:rows does not make the native dependencies before its run: $rows" >&2; exit 1; }
# Every cargo run under mise (the gate's, test:rows', a hook's, `guarded`) finds the DLLs native.sh built.
root="$(cd "$(dirname "$0")/../.." && pwd -P)"
said="$(cd "$root" && mise exec -- bash -c 'echo ":$PATH:"')"
[[ "$said" == *":$root/build/deps/bin:"* ]] || { echo "nextest test: mise's PATH lacks $root/build/deps/bin" >&2; exit 1; }
