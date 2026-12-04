#!/usr/bin/env bash
# The builder image: where the gate's Linux stages and CI run.
#
# Usage: scripts/ci/builder.sh tag                  the recipe's digest, which names the image
#        scripts/ci/builder.sh build [--push]       build it here (and push it, to the registry CHATKORD_BUILDER names)
#        scripts/ci/builder.sh run CMD...           run CMD in it, the tree mounted at /src
# The image is `localhost/chatkord-builder:<digest>`, or `$CHATKORD_BUILDER:<digest>` when that names a registry's,
# pulled when absent. A container runtime is the machine's: `CHATKORD_CONTAINER`, else podman, else docker.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
DOCKERFILE=scripts/ci/builder.Containerfile
runtime="${CHATKORD_CONTAINER:-$(command -v podman > /dev/null && echo podman || echo docker)}"

# The recipe is what the builder and the stages it is made of read: the Containerfile and every source its COPY lines
# name, so the list is the Containerfile's own and nothing here restates it. NUL-separated, one file each.
sources() {
  local named
  named=$(awk '/^COPY / && !/--from/ { for (i = 2; i < NF; i++) print $i }' "$DOCKERFILE")
  # shellcheck disable=SC2086 # a word list of paths
  # A source in the protocol submodule is listed only through it: --recurse-submodules takes tracked files alone.
  { git --no-optional-locks ls-files -z --cached --recurse-submodules -- $named
    git --no-optional-locks ls-files -z --others --exclude-standard -- $named; } |
    sort -z -u
}

# Git Bash's sha256sum marks each path `*` (binary mode) where Linux's does not: --text names one recipe alike on both.
tag() {
  { sha256sum --text "$DOCKERFILE"; sources | xargs -0 sha256sum --text; } | sha256sum | cut -c1-32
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

# On Windows, Podman runs in a Linux machine: the default one (Podman's to say, by any name) is started when stopped.
# Making one is the machine's own set-up.
machine() {
  local list default running name
  list=$(podman machine list --format '{{.Default}} {{.Running}} {{.Name}}') ||
    { echo "FAIL: Podman could not list its machines"; exit 1; }
  while read -r default running name; do
    [[ "$default" == true ]] || continue
    name="${name%\*}" # the list marks the default's name with a star
    [[ "$running" == true ]] || podman machine start "$name" > /dev/null ||
      { echo "FAIL: Podman's machine $name did not start"; exit 1; }
    return
  done <<< "$list"
  echo "FAIL: Podman has no machine here; make one with 'podman machine init'"
  exit 1
}
case "$(uname -s)" in MINGW* | MSYS*) if [[ "$runtime" == podman ]]; then machine; fi ;; esac

case "${1:-}" in
  tag) tag ;;
  build)
    shift
    format=(); [[ "$runtime" == podman ]] && format=(--format docker)
    dir=$(context)
    "$runtime" build "${format[@]}" --target builder --tag "$(image)" --file "$dir/$DOCKERFILE" "$dir"
    name=$(image)
    # One builder a machine: an older recipe's image, 4 GB each, is made again if an old commit asks for it.
    "$runtime" images --format '{{.Repository}}:{{.Tag}}' | grep "^${name%:*}:" | grep -vxF "$name" |
      xargs -r "$runtime" rmi > /dev/null || true
    [[ "${1:-}" == --push ]] && "$runtime" push "$(image)"
    echo "builder: $(image)" ;;
  run)
    shift; (( $# )) || { echo "usage: builder.sh run CMD..."; exit 2; }
    name=$(image)
    "$runtime" image exists "$name" 2> /dev/null || "$runtime" image inspect "$name" > /dev/null 2>&1 ||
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
      CHATKORD_CHANNEL CHATKORD_VERSION CHATKORD_SERVER_BASE)
    for var in "${passed[@]}"; do
      [[ -n "${!var:-}" ]] && args+=(-e "$var")
    done
    # A container runs in a cgroup of its own, outside the scope the guard made, so it is bounded alike.
    [[ "${CHATKORD_BUDGET:-}" =~ ^[0-9]+$ ]] && args+=(--memory "$CHATKORD_BUDGET" --memory-swap "$CHATKORD_BUDGET")
    [[ -t 0 ]] && args+=(-it)
    exec "$runtime" run "${args[@]}" "$name" "$@" ;;
  *) echo "usage: builder.sh tag | build [--push] | run CMD..."; exit 2 ;;
esac
