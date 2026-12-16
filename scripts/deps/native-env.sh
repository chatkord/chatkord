# shellcheck shell=bash
# The environment every cargo call in client/ takes from what scripts/deps/native.sh made, sourced by mise's [env] so a
# call outside the gate sees it too; mise names this file by its Windows path. On Windows skia-bindings unpacks the
# Skia the store built (scripts/deps/skia.sh) through build/skia, filling in {tag} and {key} itself.
case "$OSTYPE" in
  msys | cygwin) export SKIA_BINARIES_URL="file://${BASH_SOURCE[0]%/scripts/deps/*}/build/skia/{tag}/skia-binaries-{key}.tar.gz" ;;
esac
