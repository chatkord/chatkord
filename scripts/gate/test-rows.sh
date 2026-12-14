#!/usr/bin/env bash
# The tests of some client crates, compiled as the gate compiles them (scripts/gate/nextest.sh), so a writer's run and
# the landing's share the builds of one warm target.
#
# Usage: mise run test:rows CRATE... [NEXTEST_ARGS...]
set -euo pipefail
# shellcheck source=../../tools/cargo/guarded.sh
. "$(dirname "$0")/../../tools/cargo/guarded.sh" "$@"
(( $# )) || { echo "usage: mise run test:rows CRATE... [NEXTEST_ARGS...]" >&2; exit 2; }
exec "$(dirname "$0")/nextest.sh" client "$@"
