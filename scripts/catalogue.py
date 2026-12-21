#!/usr/bin/env python3
"""Write CATALOGUE.md, the list of the public items of the library.

The file names each item that a program can name (function, type, trait and
its methods, constant, macro), grouped by crate and module, with the
signature on one line and the first line of its documentation. A task brief
can hold the whole file, so an author who builds on the library sees what the
library already has.

    python3 scripts/catalogue.py           write CATALOGUE.md
    python3 scripts/catalogue.py --check   fail when CATALOGUE.md is not what
                                           the sources give

The program reads the Rust sources with a small lexer and item parser, and it
needs no compiler and no other package. It reads signatures from the source
text, so a signature that spans several lines becomes one line, and it keeps
the same words in the same order. The lexer is in `scripts/rust_items.py`.

WHAT THE FILE HOLDS. An item is listed when a user outside its crate can name
it: it is `pub`, and each module on its path is `pub`, or a `pub use` of a
public module brings it into scope. The file leaves out:

- items with `#[doc(hidden)]`, and items under `#[cfg(test)]`,
  `#[cfg(doctest)]` and the features in `TEST_FEATURES`;
- a `pub use` of an item that the file lists at its own place, and a
  `pub use` of another crate (the file lists those at the other crate);
- the impls of traits, because a trait lists the types that a program can use
  through it in the sources of the type, and not here;
- the crates in `NOT_LIBRARIES`, which are programs and not libraries.

The file is at most `LIMIT` bytes, because it goes into a prompt. The program
fails when the file passes the limit.
"""

import sys
import tomllib
from pathlib import Path

from rust_items import Crate, Item, crate_items, render_item

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "CATALOGUE.md"
LIMIT = 100_000

# The members of the workspace that are programs and not libraries: the
# command line, the issue mirror and the WebAssembly module. They call the
# library, and an author does not call them.
NOT_LIBRARIES = frozenset({"cli", "github", "wasm", "exports"})

HEADER = """\
# Catalogue of the public items of the Prodrome library

This file is generated. Do not edit it. To write it again, run
`python3 scripts/catalogue.py`. A flake check fails when it is stale.

A line is `signature // first line of the documentation`. A line under an
`impl` line is an associated item of that type. The facade crate `prodrome`
re-exports the modules of the other crates under the same names, for example
`prodrome::store` is the module `store` of `prodrome-store`. Before you write
a type or a function, look here for one that does the job.
"""


def members() -> list[Path]:
    """The directories of the workspace members, in the order of the workspace."""
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())
    return [ROOT / m for m in manifest["workspace"]["members"]]


def crate_of(directory: Path) -> Crate:
    package = tomllib.loads((directory / "Cargo.toml").read_text())
    lib = package.get("lib", {})
    name = package["package"]["name"]
    return Crate(
        name=name,
        ident=lib.get("name", name.replace("-", "_")),
        root=directory / lib.get("path", "src/lib.rs"),
    )


def section(items: list[Item]) -> list[str]:
    """The lines of one module: each item, then the items inside it."""
    lines: list[str] = []
    for item in items:
        lines.extend(render_item(item))
    return lines


def catalogue() -> tuple[str, dict[str, int]]:
    """The text of the file, and the count of items of each crate."""
    out = [HEADER]
    counts: dict[str, int] = {}
    crates = [crate_of(directory) for directory in members()]
    idents = frozenset(c.ident for c in crates)
    for crate in crates:
        if crate.root.parent.parent.name in NOT_LIBRARIES or crate.root.parent.name in NOT_LIBRARIES:
            continue
        listing = crate_items(crate, idents)
        counts[crate.name] = sum(m.count() for m in listing.modules)
        out.append(f"## {crate.name}\n")
        if listing.reexports:
            out.append(listing.reexports + "\n")
        for module in listing.modules:
            lines = section(module.items)
            if lines:
                out.append(f"### {module.path or '(root)'}")
                out.append("\n".join(lines) + "\n")
    return "\n".join(out), counts


def main(argv: list[str]) -> int:
    check = argv == ["--check"]
    if argv and not check:
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    text, counts = catalogue()
    size = len(text.encode())
    for name, n in counts.items():
        print(f"{name}: {n} items", file=sys.stderr)
    print(f"CATALOGUE.md: {size} bytes (limit {LIMIT})", file=sys.stderr)
    if size > LIMIT:
        print(
            f"CATALOGUE.md is {size - LIMIT} bytes over the limit of {LIMIT}. "
            "Shorten the lines in scripts/catalogue.py and scripts/rust_items.py.",
            file=sys.stderr,
        )
        return 1
    if check:
        if not OUT.exists() or OUT.read_text() != text:
            print(
                "CATALOGUE.md is not what the sources give. "
                "Run `python3 scripts/catalogue.py` and commit the file.",
                file=sys.stderr,
            )
            return 1
        return 0
    OUT.write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
