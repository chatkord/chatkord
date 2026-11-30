#!/usr/bin/env bash
# The dependencies checked: the engine crates unpacked first, as cargo-deny reads their patched locks, then the
# protocol's check over this tree.
#
# Usage: scripts/gate/deny.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
scripts/deps/webrtc.sh > /dev/null
exec bash protocol/scripts/gate/deny.sh
