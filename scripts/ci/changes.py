"""The workspaces a change reaches, read by CI and by the gate (GATE_WORKSPACES): a workspace is reached by a change
to what it builds from, its own directory, every directory one of its crates takes as a path dependency, every file a
crate's sources read from outside their own directory (`include_str!`, `include_bytes!`, a path joined to
`CARGO_MANIFEST_DIR`: a test's seeds, an embedded asset), the whole of a submodule one of those lies in (a build script
reads past its crate there: the protocol's schema), and every workspace it builds on, all read from `cargo metadata`,
git and the sources, never listed by hand; a path none names (the gate, the builder's recipe, CI itself)
reaches all, and prose reaches none. The change is the working tree, untracked files included, against where it left
BASE's line, a rename counted as the deletion and the addition it is. Prints one line of workspace directories, possibly
empty.

Usage: changes.py BASE | --all | --self-test
"""
import contextlib
import json
import os
import posixpath
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest import mock

root = os.path.realpath(os.path.join(os.path.dirname(__file__), "..", ".."))
WORKSPACES = ["client", "fuzz"]
# A path a source takes from where it sits, or from its crate's directory.
FROM_CRATE = re.compile(
    r'CARGO_MANIFEST_DIR"\)\)?(?:\s*\.\w+\([^)]*\))*\s*\.join\(\s*"([^"]+)",?\s*\)|CARGO_MANIFEST_DIR"\),\s*"/?([^"]+)"')
FROM_FILE = re.compile(r'\binclude_(?:str|bytes)!\(\s*"([^"]+)"\s*\)')


def members(workspace, base=root):
    """Each member of `workspace` as (name, its directory, the directories of its path dependencies), relative to the
    repository's root, from `cargo metadata`."""
    found = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked", "--offline"],
        cwd=os.path.join(base, workspace), check=True, capture_output=True, encoding="utf-8").stdout
    relative = lambda path: os.path.relpath(path, base).replace(os.sep, "/")  # noqa: E731
    return [
        (package["name"], relative(os.path.dirname(package["manifest_path"])),
         [relative(dep["path"]) for dep in package["dependencies"] if dep.get("path")])
        for package in json.loads(found)["packages"]
    ]


def reads(text, directory, crate):
    """The repository paths a Rust source in `directory` (of the crate in `crate`) reads by name, outside its crate."""
    found = set()
    for match in FROM_CRATE.finditer(text):
        found.add(posixpath.normpath(posixpath.join(crate, match[1] or match[2])))
    for match in FROM_FILE.finditer(text):
        found.add(posixpath.normpath(posixpath.join(directory, match[1])))
    return {path for path in found if not path.startswith("..") and not holds(crate, path)}


def holds(directory, path):
    return path == directory or path.startswith(directory + "/")


def sources_read(workspace, found, base=root):
    """What the sources of `workspace`'s members read from outside their own crate."""
    names = subprocess.run(["git", "ls-files", "-z", "--", f"{workspace}/**/*.rs", f"{workspace}/*.rs"], cwd=base,
                           check=True, capture_output=True, encoding="utf-8").stdout.split("\0")
    crates = sorted((directory for _, directory, _ in found), key=len, reverse=True)
    out = set()
    for name in filter(None, names):
        crate = next((c for c in crates if holds(c, name)), workspace)
        try:
            text = Path(base, name).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        out |= reads(text, posixpath.dirname(name), crate)
    return out


def submodules(base=root):
    """The paths of the repository's submodules, from the index."""
    staged = subprocess.run(["git", "ls-files", "-s", "-z"], cwd=base, check=True, capture_output=True,
                            encoding="utf-8").stdout.split("\0")
    return [entry.split("\t", 1)[1] for entry in staged if entry.startswith("160000 ")]


def graph(workspaces, members_of, read_of, modules=()):
    """{workspace: (the directories it builds from, the workspaces it builds on)}: its own directory, what its crates
    take by path from outside it, what its sources read, every submodule in `modules` one of those lies in, and the
    workspace each such path lies in."""
    result = {}
    for ws in workspaces:
        found = members_of(ws)
        own = {ws} | read_of(ws, found)
        on = set()
        for _, _, deps in found:
            for dep in deps:
                if holds(ws, dep):
                    continue
                owner_ws = next((other for other in workspaces if other != ws and holds(other, dep)), None)
                if owner_ws:
                    on.add(owner_ws)
                else:
                    own.add(dep)
        own |= {module for module in modules for path in own if holds(module, path)}
        result[ws] = (own, on)
    return result


def build_graph():
    return graph(WORKSPACES, members, sources_read, submodules())


def sources(built, workspace, seen=frozenset()):
    """Every directory `workspace` builds from, through the workspaces it builds on."""
    own, on = built[workspace]
    found = set(own)
    for other in on - seen:
        found |= sources(built, other, seen | {workspace})
    return found


def owner(built, path):
    """The deepest directory a workspace builds from that holds `path`, None for one no workspace names."""
    named = {source for workspace in built for source in built[workspace][0]}
    holding = [source for source in named if holds(source, path)]
    return max(holding, key=len, default=None)


def reached(paths, built=None):
    """The workspaces `paths` reach, in the gate's order."""
    built = built or build_graph()
    found = set()
    for path in paths:
        if path.endswith(".md"):
            continue
        source = owner(built, path)
        found |= {ws for ws in built if source is None or source in sources(built, ws)}
    return [ws for ws in WORKSPACES if ws in found]


def changed(base, root="."):
    """The paths changed since where HEAD left `base`'s line, untracked ones included, a rename as both its paths; every
    path while there is no commit yet."""
    def git(*args):
        return subprocess.run(["git", *args], cwd=root, check=True, capture_output=True, text=True).stdout

    if subprocess.run(["git", "rev-parse", "--quiet", "--verify", "HEAD"], cwd=root, capture_output=True).returncode:
        return git("ls-files", "--cached", "--others", "--exclude-standard").split()
    fork = git("merge-base", base, "HEAD").strip()
    return (git("diff", "--name-only", "--no-renames", fork) + git("ls-files", "--others", "--exclude-standard")).split()


@contextlib.contextmanager
def outside_repository():
    """Runs git as if started outside any repository: the variables a hook sets to point at one are cleared."""
    local = subprocess.run(["git", "rev-parse", "--local-env-vars"], check=True, capture_output=True, text=True).stdout.split()
    kept = {name: os.environ.pop(name) for name in local if name in os.environ}
    try:
        yield
    finally:
        os.environ.update(kept)


def self_test():
    fixture = {
        "client": [
            ("desktop", "client/desktop", ["client/screens", "protocol/proto"]),
            ("screens", "client/screens", ["client/terms"]),
            ("terms", "client/terms", []),
        ],
        "fuzz": [("fuzz", "fuzz", ["client/terms"])],
    }
    reading = {"client": {"fuzz/seeds", "client/desktop/assets"}, "fuzz": set()}
    built = graph(WORKSPACES, fixture.get, lambda ws, found: reading[ws], ["protocol", "tools"])
    # The same crates when the fuzz targets take nothing of the client's.
    apart = graph(WORKSPACES, {**fixture, "fuzz": [("fuzz", "fuzz", [])]}.get, lambda ws, found: reading[ws],
                  ["protocol", "tools"])
    cases = {
        "a fuzz target reaches the fuzz workspace alone": (built, ["fuzz/fuzz_targets/invite_link.rs"], ["fuzz"]),
        "a desktop asset reaches the client, which embeds it": (built, ["client/desktop/assets/chatkord.desktop"], WORKSPACES),
        "the desktop's code reaches the client and the fuzz targets": (built, ["client/desktop/src/main.rs"], WORKSPACES),
        "the protocol reaches the client and the fuzz targets, which build on it": (
            built, ["protocol/wire/chatkord/v1/wire.proto"], WORKSPACES),
        "the protocol's pin reaches what takes a crate from it, the whole submodule": (built, ["protocol"], WORKSPACES),
        "the protocol's pin does not reach a workspace that takes nothing from it": (apart, ["protocol"], ["client"]),
        "a seed a client test replays reaches the client, not the fuzz workspace alone": (
            built, ["fuzz/seeds/invite_link/a"], WORKSPACES),
        "a seed nothing replays reaches the fuzz workspace alone": (apart | {"client": ({"client"}, set())}, ["fuzz/seeds/a"], ["fuzz"]),
        "a crate the fuzz targets take by path reaches them": (built, ["client/terms/src/lib.rs"], WORKSPACES),
        "a crate nothing else takes by path reaches its workspace alone": (apart, ["client/terms/src/lib.rs"], ["client"]),
        "prose reaches none": (built, ["README.md", "client/terms/README.md", "protocol/wire/README.md"], []),
        "a path none names reaches all": (built, ["scripts/gate/gate.sh"], WORKSPACES),
    }
    wrong = [name for name, (made, paths, want) in cases.items() if reached(paths, made) != want]
    crate = "client/terms"
    read = reads('proto::seeds(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds"), t)\n'
                 'include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/catalogs/en.ftl"))\n'
                 'include_bytes!("../../desktop/assets/icon.png")\n'
                 'PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/refs")\n'
                 'Path::new(env!("CARGO_MANIFEST_DIR"))\n    .join(\n        "../../fuzz/wrapped",\n    )', "client/terms/src", crate)
    if read != {"fuzz/seeds", "fuzz/wrapped", "client/desktop/assets/icon.png"}:
        wrong.append(f"a file a source reads outside its crate, got {sorted(read)}")
    outer = subprocess.run(["git", "rev-parse", "--absolute-git-dir"], cwd=root, check=True, capture_output=True,
                           text=True).stdout.strip()
    index = Path(outer, "index")
    before = index.read_bytes() if index.exists() else None
    hook = {"GIT_DIR": outer, "GIT_INDEX_FILE": str(index)}
    with tempfile.TemporaryDirectory() as scratch, mock.patch.dict(os.environ, hook), outside_repository():
        subprocess.run(["git", "init", "--quiet", scratch], check=True)
        Path(scratch, "staged.md").write_text("staged\n", encoding="utf-8")
        subprocess.run(["git", "add", "staged.md"], cwd=scratch, check=True)
        try:
            first = changed("HEAD", scratch) == ["staged.md"]
        except subprocess.CalledProcessError:
            first = False
        if not first:
            wrong.append("a repository with no commit yet, whose every path is a change")
        git = ["git", "-c", "user.email=ada@example.invalid", "-c", "user.name=ada"]
        subprocess.run([*git, "commit", "--quiet", "-m", "chore: first"], cwd=scratch, check=True)
        subprocess.run(["git", "mv", "staged.md", "moved.md"], cwd=scratch, check=True)
        if sorted(changed("HEAD", scratch)) != ["moved.md", "staged.md"]:
            wrong.append("a rename counted as the deletion and the addition it is")
    if (index.read_bytes() if index.exists() else None) != before:
        wrong.append("a hook's own index, left as it was")
    for name in wrong:
        print(f"changes self-test: wrong answer for {name}", file=sys.stderr)
    if not wrong:
        print("changes self-test: every shape is answered")
    return 1 if wrong else 0


def main(args):
    sys.stdout.reconfigure(newline="\n")
    if args == ["--self-test"]:
        return self_test()
    if args == ["--all"]:
        print(" ".join(WORKSPACES))
        return 0
    if len(args) != 1:
        print(__doc__)
        return 2
    print(" ".join(reached(changed(args[0]))))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
