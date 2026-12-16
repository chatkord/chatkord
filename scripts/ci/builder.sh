#!/usr/bin/env bash
# The builder image: where the gate's Linux stages and CI run.
#
# Usage: scripts/ci/builder.sh tag                  the recipe's digest, which names the image
#        scripts/ci/builder.sh --self-test          that every file a stage's scripts source is in the stage
#        scripts/ci/builder.sh exists               whether this machine has the image (builds and pulls nothing)
#        scripts/ci/builder.sh build [--push]       build it here (and push it, to the registry CHATKORD_BUILDER names)
#        scripts/ci/builder.sh run CMD...           run CMD in it, the tree mounted at /src
# The image is `localhost/chatkord-builder:<digest>`, or `$CHATKORD_BUILDER:<digest>` when that names a registry's,
# pulled when absent. A container runtime is the machine's: `CHATKORD_CONTAINER`, else podman, else docker.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
DOCKERFILE=scripts/ci/builder.Containerfile
# shellcheck source=../deps/stamp.sh
. scripts/deps/stamp.sh
runtime="${CHATKORD_CONTAINER:-$(command -v podman > /dev/null && echo podman || echo docker)}"

# The Containerfile as lines, one parse for all that read it: `F stage parent`, `C stage source` (a COPY's, not a
# stage's), `R stage command` (a RUN, its continuations joined).
layout() {
  awk '
    { line = line $0; if (sub(/\\$/, "", line)) next; $0 = line; line = "" }
    /^FROM / { stage = $NF; print "F", stage, $2 }
    /^COPY / && !/--from/ { for (i = 2; i < NF; i++) print "C", stage, $i }
    /^RUN / { print "R", stage, substr($0, 5) }
  ' "$DOCKERFILE"
}

# The recipe is what the builder and the stages it is made of read: the Containerfile and every source its COPY lines
# name, so the list is the Containerfile's own and nothing here restates it. NUL-separated, one file each.
sources() {
  local named
  named=$(layout | awk '$1 == "C" { print $3 }')
  # shellcheck disable=SC2086 # a word list of paths
  # A source in a submodule is listed only through it: --recurse-submodules takes tracked files alone.
  { git --no-optional-locks ls-files -z --cached --recurse-submodules -- $named
    git --no-optional-locks ls-files -z --others --exclude-standard -- $named; } |
    sort -z -u
}

# The recipe's one digest (scripts/deps/stamp.sh), so the image is named as every other recipe is.
tag() {
  local files
  mapfile -d '' -t files < <(sources)
  recipe_digest "$DOCKERFILE" "${files[@]}"
}

# The build's context: the recipe's files alone, so the image can read nothing its tag does not name.
context() {
  local dir=build/builder-context file
  rm -rf "$dir" && mkdir -p "$dir"
  { printf '%s\0' "$DOCKERFILE"; sources; } | while IFS= read -r -d '' file; do
    mkdir -p "$dir/$(dirname "$file")" && cp -p "$file" "$dir/$file"
  done
  echo "$dir"
}

image() { echo "${CHATKORD_BUILDER:-localhost/chatkord-builder}:$(tag)"; }

# Whether the runtime has this recipe's image already; nothing is built or pulled.
present() { "$runtime" image exists "$1" 2> /dev/null || "$runtime" image inspect "$1" > /dev/null 2>&1; }

# On Windows, Podman runs in a WSL distribution `podman-<machine>`; its disk file never shrinks unless it is sparse.
wsl_disk() {
  local base
  base=$(powershell.exe -NoProfile -Command "(Get-ChildItem HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Lxss | \
    Get-ItemProperty | Where-Object DistributionName -eq 'podman-$1').BasePath" | tr -d '\r') && [[ -n "$base" ]] &&
    cygpath -w "$base/ext4.vhdx"
}

disk_sparse() { [[ "$(fsutil sparse queryflag "$1" 2> /dev/null)" == *'is set as sparse'* ]]; }

# A stopped machine's disk is made sparse once; a running one is left to its user, who is told.
sparse_machine() {
  local name=$1 running=$2 disk
  disk=$(wsl_disk "$name") || { echo "warning: Podman's disk for $name was not found, so its space will not return to Windows" >&2; return; }
  disk_sparse "$disk" && return
  if [[ "$running" == true ]]; then
    echo "warning: Podman's machine $name is running with a disk that is not sparse; stop it once and run this again" >&2
    return
  fi
  wsl.exe --manage "podman-$name" --set-sparse true --allow-unsafe > /dev/null 2>&1 ||
    echo "warning: Podman's disk for $name could not be made sparse, so its space will not return to Windows" >&2
}

# Space an image's removal freed inside the machine goes back to Windows only once the machine discards it.
trim_machine() {
  [[ -n "${machine_name:-}" ]] || return 0
  wsl.exe -d "podman-$machine_name" -u root fstrim -a > /dev/null 2>&1 ||
    echo "warning: Podman's disk for $machine_name could not be trimmed, so freed space stays with the machine" >&2
}

# The default machine (Podman's to say, by any name) is started when stopped. Making one is the machine's own set-up.
machine() {
  local list default running name
  list=$(podman machine list --format '{{.Default}} {{.Running}} {{.Name}}') ||
    { echo "FAIL: Podman could not list its machines" >&2; exit 1; }
  while read -r default running name; do
    [[ "$default" == true ]] || continue
    name="${name%\*}" # the list marks the default's name with a star
    machine_name=$name
    sparse_machine "$name" "$running"
    [[ "$running" == true ]] || podman machine start "$name" > /dev/null ||
      { echo "FAIL: Podman's machine $name did not start" >&2; exit 1; }
    return
  done <<< "$list"
  echo "FAIL: Podman has no machine here; make one with 'podman machine init'" >&2
  exit 1
}
# What a script sources, as paths from the tree's root: the forms `$ROOT/x` and `$(dirname "$0" or BASH_SOURCE)/x`.
sourced() {
  local script=$1 dir path
  dir=$(dirname "$script")
  { grep -oE '^[[:space:]]*(\.|source)[[:space:]]+"[^"]+"' "$script" || true; } | sed -E 's/^[[:space:]]*(\.|source)[[:space:]]+"//; s/"$//' |
    while IFS= read -r path; do
      # shellcheck disable=SC2016 # the script's own text, not an expansion
      case "$path" in
        '$ROOT/'*) echo "${path#'$ROOT/'}" ;;
        '$(dirname "$0")/'* | '$(dirname "${BASH_SOURCE[0]}")/'*) realpath -m --relative-to=. "$dir/${path#*)/}" ;;
      esac
    done
}

# Every stage has, by its own and its ancestors' COPY lines, each file its RUN-executed scripts source, however deep:
# the image is built nowhere the gate's fast pass runs, so a missing line would show only in the full gate.
self_test() {
  local rows stage copied scripts script seen todo file found
  local -i failed=0
  rows=$(layout)
  while read -r _ stage _; do
    copied=$(awk -v s="$stage" -v rows="$rows" 'BEGIN { n = split(rows, r, "\n"); for (;;) {
      for (i = 1; i <= n; i++) { split(r[i], f, " "); if (f[1] == "C" && f[2] == s) print f[3] }
      for (i = 1; i <= n; i++) { split(r[i], f, " "); if (f[1] == "F" && f[2] == s) { s = f[3]; break } }
      if (i > n) break } }')
    scripts=$(awk -v s="$stage" '$1 == "R" && $2 == s { for (i = 3; i <= NF; i++) if ($i ~ /\.sh$/) print $i }' <<< "$rows")
    todo=$scripts seen=""
    while [[ -n "$todo" ]]; do
      script=${todo%%$'\n'*}
      [[ "$todo" == *$'\n'* ]] && todo=${todo#*$'\n'} || todo=""
      [[ -n "$script" && ! " $seen " == *" $script "* ]] || continue
      seen+=" $script"
      found=0
      while read -r file; do
        [[ -n "$file" && ( "$script" == "$file" || "$script" == "$file"/* ) ]] && found=1
      done <<< "$copied"
      if (( ! found )); then echo "FAIL: stage $stage runs or sources $script, which no COPY line brings in"; failed=1; continue; fi
      todo+=$'\n'"$(sourced "$script")"
    done
  done < <(awk '$1 == "F"' <<< "$rows")
  (( failed )) && exit 1
  echo "builder: every stage has the files its scripts source"
}

case "$(uname -s)" in MINGW* | MSYS*) if [[ "$runtime" == podman && "${1:-}" != --self-test ]]; then machine; fi ;; esac

# A push in CI builds through a buildx builder that keeps every stage's layers in the registry beside the image
# (`:layers`), so a recipe change rebuilds only the stages it reaches; the default builder cannot export a cache.
layers_build() {
  local name=$1 file=$2 dir=$3
  docker buildx inspect chatkord-layers > /dev/null 2>&1 || docker buildx create --name chatkord-layers --driver docker-container > /dev/null
  docker buildx build --builder chatkord-layers --target builder --tag "$name" --file "$file" \
    --cache-from "type=registry,ref=${name%:*}:layers" --cache-to "type=registry,ref=${name%:*}:layers,mode=max" --push "$dir"
}

case "${1:-}" in
  --self-test) self_test ;;
  tag) tag ;;
  exists) present "$(image)" ;;
  build)
    shift
    format=(); [[ "$runtime" == podman ]] && format=(--format docker)
    dir=$(context)
    name=$(image)
    if [[ "${1:-}" == --push && "$runtime" == docker ]]; then
      layers_build "$name" "$dir/$DOCKERFILE" "$dir"
      echo "builder: $name"; exit 0
    fi
    "$runtime" build "${format[@]}" --target builder --tag "$name" --file "$dir/$DOCKERFILE" "$dir"
    # One builder a machine: an older recipe's image, 4 GB each, is made again if an old commit asks for it.
    "$runtime" images --format '{{.Repository}}:{{.Tag}}' | grep "^${name%:*}:" | grep -vxF "$name" |
      xargs -r "$runtime" rmi > /dev/null || true
    "$runtime" image prune -f > /dev/null || true
    trim_machine
    [[ "${1:-}" == --push ]] && "$runtime" push "$(image)"
    echo "builder: $(image)" ;;
  run)
    shift; (( $# )) || { echo "usage: builder.sh run CMD..."; exit 2; }
    name=$(image)
    present "$name" ||
      if [[ -n "${CHATKORD_BUILDER:-}" ]]; then "$runtime" pull "$name"; else "$0" build; fi
    # Windows' runtime takes a drive path, and Git Bash would rewrite /src as one.
    host="$ROOT"; vm=0
    case "$(uname -s)" in MINGW* | MSYS*) host="$(cygpath -m "$ROOT")"; export MSYS_NO_PATHCONV=1; vm=1 ;; esac
    # A mount's source must exist: the runtime makes none.
    mkdir -p build/builder
    args=(--rm --init --network host --security-opt label=disable -v "$host:/src" -v "$host/build/builder:/src/build")
    if (( vm )); then
      # The machine reaches the host's drive over 9p, which sets a file's time to the whole second: cargo's stamps then
      # read older than what a build script wrote just before, so a unit and all above it rebuild at random.
      tree=$(printf %s "$host" | sha256sum | cut -c1-12)
      args+=(-v "chatkord-target-$tree:/src/build/target" -v chatkord-cargo-registry:/usr/local/cargo/registry
        -v chatkord-cargo-git:/usr/local/cargo/git)
    else
      mkdir -p build/builder/cargo-registry
      args+=(-v "$host/build/builder/cargo-registry:/usr/local/cargo/registry")
    fi
    # The container's tests start the test server's image through this machine's runtime.
    if [[ "$runtime" == podman ]]; then
      socket=$(podman info --format '{{.Host.RemoteSocket.Path}}' 2> /dev/null || true)
      [[ -S "$socket" ]] && args+=(-v "$socket:/var/run/docker.sock")
    else
      args+=(-v /var/run/docker.sock:/var/run/docker.sock --user "$(id -u):$(id -g)" --group-add "$(stat -c %g /var/run/docker.sock)")
    fi
    # Passed by name, so no value is ever on a command line; no secret is passed: none reaches a build.
    passed=(CARGO_BUILD_JOBS GATE_BUILD_JOBS GATE_CHECK_JOBS NEXTEST_PROFILE CARGO_INCREMENTAL CARGO_PROFILE_DEV_DEBUG
      CARGO_LOG GATE_NO_CONTAINERS GATE_WORKSPACES GATE_KEEP_GOING CI PRIVACY_TERMS_UNAVAILABLE CHATKORD_REPOSITORY
      CHATKORD_CHANNEL CHATKORD_VERSION CHATKORD_SERVER_BASE GATE_SKIP_FAST)
    for var in "${passed[@]}"; do
      [[ -n "${!var:-}" ]] && args+=(-e "$var")
    done
    # A container runs in a cgroup of its own, outside the scope the guard made, so it is bounded alike.
    [[ "${CHATKORD_BUDGET:-}" =~ ^[0-9]+$ ]] && args+=(--memory "$CHATKORD_BUDGET" --memory-swap "$CHATKORD_BUDGET")
    [[ -t 0 ]] && args+=(-it)
    exec "$runtime" run "${args[@]}" "$name" "$@" ;;
  *) echo "usage: builder.sh tag | exists | build [--push] | run CMD..."; exit 2 ;;
esac
