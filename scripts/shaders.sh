#!/usr/bin/env bash
# Compiles the client's compute shaders to what is checked in beside them, as text (a Rust array of 32-bit words,
# which the guard can read and a diff can show), so a build needs no shader compiler and the client carries none: the
# GLSL ones (media/src/encode/screen/shader/*.comp) to SPIR-V by the pinned compiler that scripts/deps/glslang.sh
# builds, and the HLSL ones (*.hlsl) to DXIL by the pinned compiler that scripts/deps/dxc.sh fetches. The gate runs
# this into a scratch directory and compares, the way it does for the generated wire types.
#
# Usage: scripts/shaders.sh [output-dir]     (default: beside each source)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Each compiler is an entry of the machine's store (scripts/deps/store.sh), made once for its recipe's digest, whichever
# tree asks, and read where it is.
glslang="$(scripts/deps/store.sh ensure glslang "$(scripts/deps/glslang.sh --recipe)" -- scripts/deps/glslang.sh)"
dxc="$(scripts/deps/store.sh ensure dxc "$(scripts/deps/dxc.sh --recipe)" -- scripts/deps/dxc.sh)"

for source in client/media/src/encode/screen/shader/*.comp; do
  out="${1:-$(dirname "$source")}"
  mkdir -p "$out"
  words="$(mktemp)"
  "$glslang/bin/glslangValidator" -V --target-env vulkan1.3 -x -o "$words" "$source" >&2
  { echo "["; cat "$words"; echo "]"; } > "$out/$(basename "${source%.comp}").spv.inc"
  rm -f "$words"
done

# DXIL is a container of 32-bit words; the debug and reflection parts are left out, so the bytes are the shader's alone.
for source in client/media/src/encode/screen/shader/*.hlsl; do
  out="${1:-$(dirname "$source")}"
  mkdir -p "$out"
  binary="$(mktemp)"
  LD_LIBRARY_PATH="$dxc/dxc/lib" "$dxc/dxc/bin/dxc" -T cs_6_0 -E main -O3 -Qstrip_debug -Qstrip_reflect \
    -Fo "$binary" "$source" >&2
  {
    echo "["
    od -An -v -tx4 -w32 "$binary" | sed -E 's/^ +//; s/ +/,0x/g; s/^/\t0x/; s/$/,/'
    echo "]"
  } > "$out/$(basename "${source%.hlsl}").dxil.inc"
  rm -f "$binary"
done
