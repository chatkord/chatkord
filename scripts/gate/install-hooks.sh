#!/usr/bin/env bash
# The git hooks lefthook.yml names installed, over any hooks path set before.
#
# Usage: scripts/gate/install-hooks.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
git config --unset core.hooksPath || true
lefthook install
