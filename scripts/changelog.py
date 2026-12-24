#!/usr/bin/env python3
"""The changelog since the last release is the files of `changelog.d/`.

A pull request writes its entries in `changelog.d/<branch>.md`, with each `/`
of the branch written as `-`. Only a release changes `CHANGELOG.md`: a release
is a change that deletes files of `changelog.d/`.

    python3 scripts/changelog.py release 1.2.3

moves the entries under the heading of version 1.2.3 and today's date: first
the text under `## [Unreleased]`, then each file, in the order in which the
files arrived on the first-parent history of HEAD (for a branch cut from
`main`, the order of the merges into `main`). It deletes the files.

    python3 scripts/changelog.py check

fails when `CHANGELOG.md` differs from the merge base with `origin/main` and
the change is not a release.

Both read the history, so both first fetch the whole history into a shallow
checkout. Run them from the repository root.
"""

import datetime
import re
import subprocess
import sys
from pathlib import Path

LOG = Path("CHANGELOG.md")
FILES = "changelog.d"
UNRELEASED = "## [Unreleased]\n"


def git(*args):
    return subprocess.run(
        ["git", *args], capture_output=True, text=True, check=True
    ).stdout.strip()


def unshallow():
    if git("rev-parse", "--is-shallow-repository") == "true":
        # HEAD is fetched by name: the merge commit that the CI checks out
        # for a pull request is not in the history of `main`.
        git(
            "fetch", "--quiet", "--unshallow", "origin",
            git("rev-parse", "HEAD"), "+refs/heads/main:refs/remotes/origin/main",
        )


def arrived():
    """The files of `changelog.d/`, in the order in which they arrived."""
    added = git(
        "log", "--first-parent", "--reverse", "--diff-filter=A", "--no-renames",
        "--name-only", "--format=", "--", f"{FILES}/*.md",
    ).split()
    # A name that a release deleted can come back: the last arrival counts.
    latest = list(dict.fromkeys(reversed(added)))[::-1]
    return [path for path in map(Path, latest) if path.exists()]


def release(version):
    files = arrived()
    if not files:
        sys.exit(f"{FILES}/ holds no file, so there is nothing to release")
    head, rest = LOG.read_text().split(UNRELEASED, 1)
    pending, released = rest.split("\n## [", 1)
    entries = [pending, *(path.read_text() for path in files)]
    body = "\n\n".join(text.strip("\n") for text in entries if text.strip())
    LOG.write_text(
        f"{head}{UNRELEASED}\n## [{version}] - {datetime.date.today()}\n\n"
        f"{body}\n\n## [{released}"
    )
    for path in files:
        path.unlink()


def check():
    base = git("merge-base", "origin/main", "HEAD")
    # The rule binds a change that starts from a tree that holds this script.
    if not git("ls-tree", base, "scripts/changelog.py"):
        return
    edited = git("diff", "--name-only", base, "--", str(LOG))
    released = git(
        "diff", "--name-only", "--no-renames", "--diff-filter=D", base, "--", FILES
    )
    if edited and not released:
        sys.exit(
            f"{LOG} changed, and only a release changes it.\n"
            f"Move your entry to {FILES}/<branch>.md (write each / of the branch"
            f" as -), and restore the file:\n"
            f"    git checkout {base[:12]} -- {LOG}"
        )


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["release", version] if re.fullmatch(r"\d+\.\d+\.\d+", version):
            unshallow()
            release(version)
        case ["check"]:
            unshallow()
            check()
        case _:
            sys.exit(f"usage: {sys.argv[0]} release <major.minor.patch> | check")
