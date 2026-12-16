#!/usr/bin/env bash
# The gate's own rules answer their self-tests: what a change reaches (CI's too); how a package's notices reflow a
# licence's text; what the weekly dependency check finds; what the next release is; what a commit's clippy lints; that
# every nextest run compiles one selection, after the native dependencies, which it finds; and that the builder image's
# stages hold every file their scripts source.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=../../tools/find-python.sh
. tools/find-python.sh
[[ -n "${PYTHON:-}" ]] || { echo "FAIL: no Python $PYTHON_FLOOR+" >&2; exit 1; }
$PYTHON -I scripts/ci/changes.py --self-test
$PYTHON -I scripts/ci/gated.py --self-test
$PYTHON -I tools/gate/record.py --self-test
$PYTHON -I scripts/package/notices.py --self-test
$PYTHON -I scripts/deps/released.py --self-test
$PYTHON -I scripts/release/next.py --self-test
$PYTHON -I scripts/gate/clippy_touched.py --self-test
bash scripts/gate/clippy-touched-test.sh
bash scripts/gate/nextest-test.sh
bash scripts/download-test.sh
bash scripts/deps/stamp.sh --self-test
bash scripts/deps/store.sh --self-test
scripts/ci/builder.sh --self-test
