#!/usr/bin/env bash
# The tests of some client crates, compiled as the gate compiles them (scripts/gate/nextest.sh), so a writer's run and
# the landing's share the builds of one warm target.
#
# Usage: mise run test:rows CRATE... [NEXTEST_ARGS...]
set -euo pipefail
# shellcheck source=../../tools/cargo/guarded.sh
. "$(dirname "$0")/../../tools/cargo/guarded.sh" "$@"
(( $# )) || { echo "usage: mise run test:rows CRATE... [NEXTEST_ARGS...]" >&2; exit 2; }
# What the gate makes before any cargo call; NEXTEST_DRY=1 names it instead, as nextest.sh prints its command.
if [[ -n "${NEXTEST_DRY:-}" ]]; then
  echo scripts/deps/native.sh
else
  "$(dirname "$0")/../deps/native.sh"
fi
exec "$(dirname "$0")/nextest.sh" client "$@"
