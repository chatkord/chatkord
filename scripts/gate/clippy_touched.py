#!/usr/bin/env python3
"""The packages a commit's clippy lints, one workspace a line: those whose files are staged, changed or untracked, and
every package of the workspaces CI's rule reaches (scripts/ci/changes.py) that depends on one through a path, however
far. A path no member holds lints each workspace it reaches whole only when it can change a clippy result: Rust,
manifests, proto and Slint sources, a lock, a cargo config, a file in a directory a member takes as a path dependency, or
a native-build patch; the gate's scripts and the like lint nothing. A moved protocol pin stands for the paths that
changed inside the submodule between the two pins. Packages are read from `cargo metadata --no-deps`.

Usage: clippy_touched.py          lines of `WORKSPACE PACKAGE...`, or `WORKSPACE --workspace`
       clippy_touched.py --self-test
"""
import json
import os
import subprocess
import sys

sys.dont_write_bytecode = True
root = os.path.realpath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(root, "scripts", "ci"))
from changes import WORKSPACES, changed, reached  # noqa: E402  (CI's own rule of what a change reaches)

WHOLE = "--workspace"
SOURCES = {".rs", ".toml", ".proto", ".slint"}
BUILD_INPUTS = ("patches",)  # what the native dependencies are built from, applied before the client is linted
SUBMODULE = "protocol"


def git(*args, cwd=root):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, encoding="utf-8").stdout


def expand_pin(paths):
    """`paths` with a moved submodule pin replaced by the paths changed inside it between the pins, prefixed; the
    pin itself stays when the commits cannot be compared. The submodule's own uncommitted changes count too."""
    if SUBMODULE not in paths:
        return paths
    sub = os.path.join(root, SUBMODULE)

    def inside(*args):
        return git(*args, cwd=sub).split()

    try:
        old = git("ls-tree", "HEAD", SUBMODULE).split()[2]
        new = git("ls-files", "-s", SUBMODULE).split()[1]
        names = inside("diff", "--name-only", old, new) if old != new else []
        names += inside("diff", "--name-only", "HEAD") + inside("ls-files", "--others", "--exclude-standard")
    except (subprocess.CalledProcessError, IndexError, OSError):
        return paths
    return [path for path in paths if path != SUBMODULE] + [f"{SUBMODULE}/{name}" for name in sorted(set(names))]


def can_lint(path, inputs):
    """Whether a path outside every member can change a clippy result."""
    name = os.path.basename(path)
    return (os.path.splitext(name)[1] in SOURCES or name == "Cargo.lock" or ".cargo" in path.split("/")
            or path.split("/")[0] in BUILD_INPUTS or any(holds(directory, path) for directory in inputs))


def members(workspace):
    """Each member of `workspace` as (name, its directory, the directories of its path dependencies), relative."""
    found = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked", "--offline"],
        cwd=os.path.join(root, workspace), check=True, capture_output=True, encoding="utf-8").stdout
    relative = lambda path: os.path.relpath(path, root).replace(os.sep, "/")  # noqa: E731
    return [
        (package["name"], relative(os.path.dirname(package["manifest_path"])),
         [relative(dep["path"]) for dep in package["dependencies"] if dep.get("path")])
        for package in json.loads(found)["packages"]
    ]


def holds(directory, path):
    return path == directory or path.startswith(directory + "/")


def plan(paths, workspaces, members_of):
    """{workspace: sorted packages, or [WHOLE]} for `paths`, over the `workspaces` they reach."""
    packages = {ws: members_of(ws) for ws in workspaces}
    every = [(ws, name, directory, deps) for ws, found in packages.items() for name, directory, deps in found]
    inputs = {dep for *_, deps in every for dep in deps}
    whole, touched = set(), set()
    for path in paths:
        if path.endswith(".md"):
            continue
        holding = [entry for entry in every if holds(entry[2], path)]
        if holding:
            touched.add(max(holding, key=lambda entry: len(entry[2]))[2])
        elif can_lint(path, inputs):
            mine = [ws for ws in workspaces if holds(ws, path)]
            whole.update(mine or reached([path]))
    # Every package that reaches a touched one through its path dependencies.
    grew = True
    while grew:
        grew = False
        for _, _, directory, deps in every:
            if directory not in touched and any(dep in touched for dep in deps):
                touched.add(directory)
                grew = True
    result = {}
    for ws, found in packages.items():
        if ws in whole:
            result[ws] = [WHOLE]
        elif names := sorted(name for name, directory, _ in found if directory in touched):
            result[ws] = names
    return {ws: result[ws] for ws in WORKSPACES if ws in result}


def expand_pin_with(paths, names):
    return [p for p in paths if p != SUBMODULE] + [f"{SUBMODULE}/{n}" for n in names]


def self_test():
    fixture = {
        # A dependent listed before what it depends on, so one pass over them is not enough.
        "client": [
            ("desktop", "client/desktop", ["client/screens", "protocol/proto"]),
            ("screens", "client/screens", ["client/terms"]),
            ("terms", "client/terms", []),
            ("words", "client/words", []),
        ],
        "fuzz": [("fuzz", "fuzz", ["client/terms"])],
    }
    cases = {
        "a package and what depends on it, however far": (
            (["client/terms/src/lib.rs"], ["client", "fuzz"]), {"client": ["desktop", "screens", "terms"], "fuzz": ["fuzz"]}),
        "a package nothing depends on lints alone": (
            (["client/words/src/lib.rs"], ["client"]), {"client": ["words"]}),
        "a workspace's own file outside its members lints it whole": (
            (["client/Cargo.lock"], ["client"]), {"client": [WHOLE]}),
        "a path no workspace holds lints each it reaches whole": (
            (["protocol/proto/src/lib.rs"], ["client", "fuzz"]), {"client": [WHOLE], "fuzz": [WHOLE]}),
        "a protocol script lints nothing": ((["protocol/scripts/gate/x.sh"], ["client", "fuzz"]), {}),
        "a protocol path-dependency's data lints whole": (
            (["protocol/proto/data/x.bin"], ["client", "fuzz"]), {"client": [WHOLE], "fuzz": [WHOLE]}),
        "a gate script lints nothing": ((["scripts/gate/android.sh"], ["client", "fuzz"]), {}),
        "a cargo config lints whole": ((["client/.cargo/config.toml"], ["client"]), {"client": [WHOLE]}),
        "the toolchain lints each workspace whole": (
            (["rust-toolchain.toml"], ["client", "fuzz"]), {"client": [WHOLE], "fuzz": [WHOLE]}),
        "a native patch lints whole": ((["patches/webrtc/a.patch"], ["client", "fuzz"]), {"client": [WHOLE], "fuzz": [WHOLE]}),
        "prose lints nothing": ((["client/terms/README.md", "README.md"], ["client"]), {}),
    }
    pinned = {"a pin move touching only scripts": (["protocol"], ["scripts/x.sh"], {}),
              "a pin move touching proto sources": (["protocol"], ["proto/src/lib.rs"], {"client": [WHOLE], "fuzz": [WHOLE]}),
              "a pin move touching the lint table": (["protocol"], ["clippy.toml"], {"client": [WHOLE], "fuzz": [WHOLE]})}
    wrong = [name for name, (paths, names, want) in pinned.items()
             if plan(expand_pin_with(paths, names), ["client", "fuzz"], fixture.get) != want]
    wrong += [name for name, ((paths, workspaces), want) in cases.items()
             if plan(paths, workspaces, fixture.get) != want]
    for name in wrong:
        print(f"clippy_touched self-test: wrong answer for {name}")
    if not wrong:
        print("clippy_touched self-test: every shape is answered")
    return 1 if wrong else 0


def main(args):
    sys.stdout.reconfigure(newline="\n")
    if args == ["--self-test"]:
        return self_test()
    if args:
        print(__doc__)
        return 2
    paths = expand_pin(changed("HEAD"))
    for ws, names in plan(paths, reached(paths), members).items():
        print(ws, *names)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
