#!/usr/bin/env python3
"""Check the numbers of the laws in SPEC.md section 9, and each citation of one.

A law's number is an identifier. Code, tests and documents cite it, so it
must be unique, it must not move once a release holds it, and each citation
must name a law that the SPEC holds. The script checks these facts:

- SPEC section 9 holds each law number once, and the numbers rise by one
  from item to item. The only gaps allowed are the numbers in `RESERVED`.
- Each law item has the number that a Markdown renderer shows for it. A
  renderer numbers a list from its first item, so an item written out of
  order shows another number than the one that the text cites.
- Each "law N" in a tracked text file of the repository (also "laws N, M",
  "laws N to M", "law_N" in a test name) names a number that section 9
  holds, or a number in `RESERVED`.

THE SCRIPT CANNOT CHECK MEANING. It cannot tell whether law N says what the
citing sentence needs. A person must read each new citation and the law that
it names. The script only finds a citation of a number that no law holds.

Run it from the repository root, in a git checkout:

    python3 scripts/law_numbers.py
"""

import re
import subprocess
import sys
from pathlib import Path

# The numbers that a design note holds for laws that no release has yet. See
# the table of stages in `docs/design-kernel-definitions.md`. No law holds
# them, so section 9 has a gap here, and a document may cite them.
#
# The numbers 169 to 189 are held for the laws of the plan stage that is
# written beside the entries of a todo (laws 190 to 193). Remove each number
# from the set when a law holds it.
RESERVED = frozenset(range(100, 105)) | frozenset(range(169, 190))

ITEM = re.compile(r"(\d+)\. ")

# A line break inside a comment, with the comment marker of the line.
BREAK = r"\n[ \t]*(?://[/!]?|#|\*|>)?[ \t]*"
GAP = rf"(?:[ \t]|{BREAK})+"
NUMBER = r"\d+"
# A citation: `law 7`, `Laws 7, 9 and 12`, `laws 7 to 9`, `law_7`.
CITATION = re.compile(
    rf"(?<![A-Za-z])[Ll]aws?(?:{GAP}|_)({NUMBER}"
    rf"(?:(?:{GAP})?(?:,|;|and|or|to|–|—|-|&)(?:{GAP})?{NUMBER})*)"
)
SEPARATOR = re.compile(rf"(?:{GAP})?(,|;|and|or|to|–|—|-|&)(?:{GAP})?")

SKIPPED = re.compile(r"\.(lock|png|svg|ico|woff2?|wasm)$|^(target|result)/")


def section_nine(spec):
    """The lines of section 9, as (line number, text) pairs."""
    lines = spec.split("\n")
    start = lines.index("## 9. Laws")
    end = next(
        i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")
    )
    return [(i + 1, lines[i]) for i in range(start + 1, end)]


def law_items(spec):
    """Each law item of section 9 as (line, written number, rendered number).

    A list ends at a line that is neither blank, nor indented, nor an item.
    The renderer numbers a list from the number of its first item.
    """
    items = []
    start = None
    seen = 0
    blank = False
    for line, text in section_nine(spec):
        item = ITEM.match(text)
        if item:
            number = int(item.group(1))
            if start is None:
                start = number
            items.append((line, number, start + seen))
            seen += 1
            blank = False
        elif text.strip() == "":
            blank = True
        elif not text.startswith(" ") and blank:
            start, seen, blank = None, 0, False
    return items


def spec_problems(spec):
    """The faults of the numbering of section 9, as sentences."""
    problems = []
    previous = None
    held = set()
    for line, number, rendered in law_items(spec):
        if number in held:
            problems.append(f"SPEC.md:{line}: law {number} is numbered twice")
        elif previous is not None and number < previous:
            problems.append(
                f"SPEC.md:{line}: law {number} follows law {previous}"
            )
        elif previous is not None and number != previous + 1:
            missing = set(range(previous + 1, number)) - RESERVED
            if missing:
                problems.append(
                    f"SPEC.md:{line}: laws {sorted(missing)} are missing"
                    f" between law {previous} and law {number}"
                )
        if rendered != number:
            problems.append(
                f"SPEC.md:{line}: law {number} renders as {rendered}"
            )
        held.add(number)
        previous = number
    return problems


def citations(text):
    """Each citation in a text, as (line number, cited number)."""
    found = []
    for match in CITATION.finditer(text):
        line = text.count("\n", 0, match.start()) + 1
        found.extend((line, n) for n in cited_numbers(match.group(1)))
    return found


def cited_numbers(span):
    """The numbers of one citation, with each range written out."""
    parts = SEPARATOR.split(span)
    numbers = [int(parts[0])]
    for separator, number in zip(parts[1::2], parts[2::2]):
        number = int(number)
        if separator in ("to", "–", "—", "-"):
            numbers.extend(range(numbers[-1] + 1, number + 1))
        else:
            numbers.append(number)
    return numbers


def tracked_files():
    names = subprocess.run(
        ["git", "ls-files"], capture_output=True, text=True, check=True
    ).stdout.split("\n")
    return [name for name in names if name and not SKIPPED.search(name)]


def text_problems(held, name, text):
    """Each citation in a text of a number that is not in `held`."""
    return [
        f"{name}:{line}: law {number} does not exist"
        for line, number in citations(text)
        if number not in held
    ]


def citation_problems(spec, files):
    """Each citation in the files of a number that no law holds."""
    held = {number for _, number, _ in law_items(spec)} | RESERVED
    problems = []
    for name in files:
        try:
            text = Path(name).read_text()
        except (UnicodeDecodeError, FileNotFoundError):
            continue
        problems.extend(text_problems(held, name, text))
    return problems


def main():
    spec = Path("SPEC.md").read_text()
    problems = spec_problems(spec) + citation_problems(spec, tracked_files())
    for problem in problems:
        print(problem)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
