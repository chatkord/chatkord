#!/usr/bin/env bash
# Builds, on Windows, the Skia the client's skia-bindings takes as prebuilt binaries: no prebuilt Skia is published for
# the static CRT the engine needs, and its source build fails from a tree, whose paths climbed from cargo's build folder
# pass the 260 characters ninja's Windows path handling allows. So it is built once per machine, here, with the
# source, the target folder and the export side by side in the store's short scratch, and skia-bindings' own export
# writes the archive, named by the tag and key the client's build looks for (scripts/deps/native-env.sh).
#
# Usage: scripts/deps/skia.sh      (Git Bash, with the tree's mise pins installed; native.sh asks the store for it)
# Output: $PREFIX/<tag>/skia-binaries-<key>.tar.gz
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# The tree's own pins, whoever runs this: the bytes and the digest are the same under mise's environment and outside it.
pinned() {
  mise -C "$ROOT" where "$1" 2> /dev/null || { echo "FAIL: $1 is pinned in mise.toml but not installed: run \`mise install\`" >&2; exit 1; }
}
llvm=$(cygpath -m "$(pinned github:llvm/llvm-project)")
ninja=$(cygpath -m "$(pinned aqua:ninja-build/ninja)")/ninja.exe
first_line() { local line; "$@" | { read -r line; echo "$line"; cat > /dev/null; }; }
# The skia-bindings the client's graph resolves on this machine, the features it resolves it with, and the tools.
words=(
  "$(cd "$ROOT/client" && cargo tree --locked --workspace -i skia-bindings --depth 0 -e normal -f '{p} {f}')"
  "$(first_line "$llvm/bin/clang-cl" --version)"
  "$(first_line "$ninja" --version)"
)
# shellcheck source=stamp.sh
. "$ROOT/scripts/deps/stamp.sh"
recipe_files() { echo scripts/deps/skia.sh; }
recipe_words() { printf '%s\n' "${words[@]}"; }
recipe_flag "$@"
PREFIX=${PREFIX:?the store sets PREFIX}
SRC=${SRC:?the store sets SRC}
# shellcheck source=../../tools/find-python.sh
. "$ROOT/tools/find-python.sh"
[[ -n "${PYTHON:-}" ]] || { echo "FAIL: no Python $PYTHON_FLOOR+" >&2; exit 1; }
# shellcheck source=source.sh
. "$ROOT/scripts/deps/source.sh"

read -r _ version features <<< "${words[0]}"
version=${version#v}
# The commit the crate was published from names its binaries, and its checkout is what skia-bindings exports from.
crate=$(cd "$ROOT/client" && cargo metadata --locked --format-version 1 | $PYTHON -I -c '
import json, pathlib, sys
pkg = next(p for p in json.load(sys.stdin)["packages"] if p["name"] == "skia-bindings" and p["version"] == sys.argv[1])
print(pathlib.Path(pkg["manifest_path"]).parent)' "$version")
commit=$($PYTHON -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["git"]["sha1"])' "$crate/.cargo_vcs_info.json")
fetch_branch r https://github.com/rust-skia/rust-skia.git "$version" "$commit"

# Skia at the commit the checkout pins, beside the target folder, so a compile line climbs only to the scratch.
skia_commit=$(git -C "$SRC/r" ls-tree HEAD skia-bindings/skia | { read -r _ _ sha _; echo "$sha"; })
modules=$SRC/r/.gitmodules
module=$(git config -f "$modules" --get-regexp '^submodule\..*\.path$' '^skia-bindings/skia$' | { read -r k _; echo "${k%.path}"; })
fetch_branch s "$(git config -f "$modules" "$module.url")" skia-bindings/skia "$skia_commit"
(cd "$SRC/s" && GIT_SYNC_DEPS_SKIP_EMSDK=1 $PYTHON tools/git-sync-deps > /dev/null)
# The export carries the licence from the submodule's place, which the build itself never reads.
cp "$SRC/s/LICENSE" "$SRC/r/skia-bindings/skia/LICENSE"

# A crate asking for skia-bindings as the client does, from the checkout, with the client's build settings (its
# toolchain and .cargo/config.toml, read from client/) and its lock, so the build tools are the client's versions.
mkdir -p "$SRC/c"
IFS=, read -ra wanted <<< "$features"
listed=
for feature in "${wanted[@]}"; do listed+="\"$feature\", "; done
printf '%s\n' '[package]' 'name = "skia-store"' 'version = "0.0.0"' 'edition = "2024"' 'publish = false' \
  '[lib]' 'path = "lib.rs"' '[workspace]' '[dependencies]' \
  "skia-bindings = { version = \"=$version\", default-features = false, features = [${listed%, }] }" \
  '[patch.crates-io]' 'skia-bindings = { path = "../r/skia-bindings" }' > "$SRC/c/Cargo.toml"
: > "$SRC/c/lib.rs"
cp "$ROOT/client/Cargo.lock" "$SRC/c/Cargo.lock"
(cd "$ROOT/client" && LLVM_HOME="$llvm" LIBCLANG_PATH="$llvm/bin" SKIA_NINJA_COMMAND="$ninja" \
  CARGO_TARGET_DIR="$(cygpath -m "$SRC/t")" SKIA_SOURCE_DIR="$(cygpath -m "$SRC/s")" \
  BUILD_ARTIFACTSTAGINGDIRECTORY="$(cygpath -m "$SRC/x")" cargo build --manifest-path "$SRC/c/Cargo.toml" -p skia-bindings)

tag=$(< "$SRC/x/skia-binaries/tag.txt")
key=$(< "$SRC/x/skia-binaries/key.txt")
mkdir -p "$PREFIX/$tag"
tar --force-local -czf "$PREFIX/$tag/skia-binaries-$key.tar.gz" -C "$SRC/x" skia-binaries
echo "Skia $tag built into $PREFIX/$tag/skia-binaries-$key.tar.gz"
