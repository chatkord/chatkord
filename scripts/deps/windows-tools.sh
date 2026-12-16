# shellcheck shell=bash
# The Windows build toolset the recipes share: MSVC's environment, and the pinned build tools (meson, ninja, CMake) in a
# venv made from the checked wheels, so no recipe takes whatever the machine happens to have. Sourced after ROOT is set.

# msvc_reexec [NAME=value...] -- <shell.exe> [shell flags]: when this shell has no compiler environment, runs the
# calling script again in that shell under vcvars with each NAME=value set, and does not return. Git Bash's PATH has a
# coreutils `link` where MSVC's linker must be, which pinned_tools puts right.
msvc_reexec() {
  [ -z "${VCToolsInstallDir:-}" ] || return 0
  local installer vs run sets=()
  while [ "$1" != -- ]; do sets+=("$1"); shift; done
  shift
  installer="/c/Program Files (x86)/Microsoft Visual Studio/Installer"
  vs=$("$installer/vswhere.exe" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
  [ -n "$vs" ] || { echo "FAIL: no Visual Studio with the C++ build tools" >&2; exit 1; }
  mkdir -p "$ROOT/build/deps-src"
  run=$ROOT/build/deps-src/msvc-$(basename "$0" .sh).cmd
  {
    printf '@call "%s\\VC\\Auxiliary\\Build\\vcvars64.bat" >nul || exit /b 1\n' "$vs"
    [ ${#sets[@]} -eq 0 ] || printf '@set %s\n' "${sets[@]}"
    printf '@"%s" %s %%*\n' "$1" "${*:2}"
  } > "$run"
  PATH="$installer:$PATH" exec cmd //c "$(cygpath -w "$run")" "$(cygpath -u "$0")"
}

# pinned_tools: the venv in $SRC/tools, made again when the wheels change, and MSVC's bin and the venv first on PATH.
pinned_tools() {
  local wheels tools
  # shellcheck source=../../tools/find-python.sh
  . "$ROOT/tools/find-python.sh"
  [ -n "$PYTHON" ] || { echo "FAIL: no Python $PYTHON_FLOOR+ for the build tools" >&2; exit 1; }
  "$ROOT/scripts/deps/python-tools.sh"
  wheels=$(cygpath -m "$ROOT/build/deps-src/wheels")
  # The real folder, so a slot reaching it through a link names the venv as the tree that made it.
  tools=$(cygpath -m "$(cd "$SRC" && pwd -P)/tools")
  made_here "$tools"
  if ! cmp -s "$wheels/.lock" "$tools/.lock"; then
    rm -rf "$tools"
    $PYTHON -m venv "$tools"
    "$tools/Scripts/python.exe" -m pip -q install --no-index --find-links "$wheels" meson ninja cmake
    cp "$wheels/.lock" "$tools/.lock"
  fi
  PATH="$(cygpath -u "$VCToolsInstallDir")bin/Hostx64/x64:$(cygpath -u "$tools")/Scripts:$PATH"
  export PATH
}
