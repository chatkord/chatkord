#!/usr/bin/env python3
"""Passes when a commit's tree is one CI's gate passed, or differs from one only by files the gate does not build.

From the commit down main's first parents: a commit whose own checks passed is gated; one whose changes over its
first parent are all exempt (release-please's own files, and any path ci.yml ignores) is gated if its parent is; a
merge whose tree is its second parent's is gated if that parent's checks passed. Anything else is refused with one
sentence. The checks are the contexts `.github/rulesets/main.json` requires; nothing is run, only read.

Usage: gated.py <commit>   (GH_TOKEN and GITHUB_REPOSITORY from the environment, as in a workflow)
       gated.py --self-test
"""
import json
import os
import re
import subprocess
import sys
import tempfile

root = os.path.realpath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(root, "scripts", "ci"))
from changes import outside_repository  # noqa: E402
# How far down main it looks for a gated tree before it gives up.
DEPTH = 50


def run(*args):
    return subprocess.run(args, cwd=root, check=True, capture_output=True, encoding="utf-8").stdout


def git(*args):
    return run("git", *args).strip()


def glob(pattern):
    """A GitHub Actions path filter as a regex: `**` crosses folders, `*` and `?` do not."""
    parts = re.split(r"(\*\*|\*|\?)", pattern)
    wild = {"**": ".*", "*": "[^/]*", "?": "[^/]"}
    return re.compile("".join(wild.get(part, re.escape(part)) for part in parts))


def exempt():
    """The paths no gate builds: what ci.yml skips, and the files a release pull request writes."""
    ci = json.loads(run("yq", "-o", "json", ".github/workflows/ci.yml"))
    patterns = [glob(p) for p in ci["on"]["pull_request"].get("paths-ignore", [])]
    config = json.load(open(os.path.join(root, "release-please-config.json"), encoding="utf-8"))
    files = {".release-please-manifest.json"}
    for package in config["packages"].values():
        files.add(package.get("changelog-path", "CHANGELOG.md"))
        files.update(package.get("extra-files", []))
        # The `simple` release type keeps its version in version.txt.
        if package.get("release-type", config.get("release-type")) == "simple":
            files.add("version.txt")
    return lambda path: path in files or any(p.fullmatch(path) for p in patterns)


def required():
    rules = json.load(open(os.path.join(root, ".github/rulesets/main.json"), encoding="utf-8"))["rules"]
    return {
        check["context"]
        for rule in rules
        if rule["type"] == "required_status_checks"
        for check in rule["parameters"]["required_status_checks"]
    }


def passed(commit, contexts, repo):
    """Every required check concluded `success` on this commit, as run by GitHub Actions."""
    runs = json.loads(
        run("gh", "api", "--paginate", "--slurp", f"repos/{repo}/commits/{commit}/check-runs?filter=latest")
    )
    won = {
        check["name"]
        for page in runs
        for check in page["check_runs"]
        if check["app"]["slug"] == "github-actions" and check["conclusion"] == "success"
    }
    return contexts <= won


def parents(commit):
    return git("rev-list", "--parents", "-n", "1", commit).split()[1:]


def gated(commit, repo):
    """None when the commit's tree was gated, else the sentence that says why not."""
    skips = exempt()
    contexts = required()
    for _ in range(DEPTH):
        short = git("rev-parse", "--short", commit)
        if passed(commit, contexts, repo):
            return None
        above = parents(commit)
        if not above:
            return f"{short} is the first commit and no gate passed on it."
        changed = git("diff", "--name-only", "--no-renames", above[0], commit).splitlines()
        if all(skips(path) for path in changed):
            commit = above[0]
            continue
        if len(above) == 2 and git("rev-parse", f"{commit}^{{tree}}") == git("rev-parse", f"{above[1]}^{{tree}}"):
            if passed(above[1], contexts, repo):
                return None
            return f"{short} merges {git('rev-parse', '--short', above[1])}, on which the gate did not pass."
        return f"{short} changes what the gate builds, and no gate passed on that tree."
    return f"No gated tree within {DEPTH} commits below {git('rev-parse', '--short', commit)}."


def self_test():
    """The walk down main's first parents, over a scratch history whose checks pass where the test says."""
    global root, passed, exempt, required
    saved = root, passed, exempt, required
    wrong = []
    try:
        cases = {"a `**` crosses folders": glob("**.md").fullmatch("a/b.md") is not None,
                 "a `*` does not": glob("*.md").fullmatch("a/b.md") is None,
                 "a `?` is one character": glob("a?").fullmatch("ab") is not None and glob("a?").fullmatch("a/") is None}
        with tempfile.TemporaryDirectory() as scratch, outside_repository():
            root = scratch
            git("init", "-q", "-b", "main")
            git("config", "user.email", "ada@example.invalid")
            git("config", "user.name", "ada")

            def commit(path, text, message):
                with open(os.path.join(scratch, path), "w", encoding="utf-8") as file:
                    file.write(text)
                git("add", "-A")
                git("commit", "-q", "-m", message)
                return git("rev-parse", "HEAD")

            first = commit("src.rs", "a", "feat: first")
            prose = commit("notes.md", "a", "docs: prose")
            code = commit("src.rs", "b", "fix: code")
            with open(os.path.join(scratch, "notes.md"), "w", encoding="utf-8") as file:
                file.write("b")
            mixed = commit("src.rs", "c", "fix: code with prose")
            git("mv", "src.rs", "moved.md")
            git("commit", "-q", "-m", "refactor: a code file renamed to prose")
            renamed = git("rev-parse", "HEAD")
            gone = {first}
            exempt = lambda: (lambda path: path.endswith(".md"))  # noqa: E731
            required = lambda: {"gate"}  # noqa: E731
            passed = lambda commit, contexts, repo: commit in gone  # noqa: E731
            cases["a commit whose checks passed is gated"] = gated(first, "o/r") is None
            cases["a commit past only exempt files stands on its parent"] = gated(prose, "o/r") is None
            refusal = gated(code, "o/r")
            cases["a commit that changes what the gate builds, after none passed, is refused"] = (
                refusal is not None and "changes what the gate builds" in refusal)
            gone.add(code)
            gone.add(mixed)
            refusal = gated(renamed, "o/r")
            cases["a code file renamed to prose is refused, its old path counting"] = (
                refusal is not None and "changes what the gate builds" in refusal)
            gone.discard(mixed)
            refusal = gated(mixed, "o/r")
            cases["one non-exempt file among exempt ones is refused"] = refusal is not None and "changes what" in refusal
            cases["a commit is gated once its own checks passed"] = gated(code, "o/r") is None
            gone.clear()
            refusal = gated(first, "o/r")
            cases["the first commit with no pass is refused"] = refusal is not None and "first commit" in refusal
        wrong = [name for name, right in cases.items() if not right]
    finally:
        root, passed, exempt, required = saved
    for name in wrong:
        print(f"gated self-test: wrong answer for {name}", file=sys.stderr)
    if not wrong:
        print("gated self-test: every shape is answered")
    return 1 if wrong else 0


def main():
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    commit = git("rev-parse", "--verify", f"{sys.argv[1]}^{{commit}}")
    refusal = gated(commit, os.environ["GITHUB_REPOSITORY"])
    if refusal:
        print(f"::error::{refusal}")
        sys.exit(1)
    print(f"{commit} was gated.")


if __name__ == "__main__":
    main()
