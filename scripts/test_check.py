#!/usr/bin/env python3
"""Check that the CI runs `scripts/check.sh` and no other cargo or python command.

The workflow `.github/workflows/ci.yml` runs the checks of a push through the
script, so a contributor who runs the script runs the same commands. The
tests read the workflow as text. Run it from the repository root:

    python3 scripts/test_check.py
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).parent.parent
WORKFLOW = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
SCRIPT = (ROOT / "scripts" / "check.sh").read_text()
MEMBERS = re.search(r"members = \[(.*?)\]", (ROOT / "Cargo.toml").read_text()).group(1)


def commands(text):
    """The text of `text` without comment lines."""
    return "\n".join(l for l in text.splitlines() if not l.lstrip().startswith("#"))


class Check(unittest.TestCase):
    def test_the_workflow_runs_no_cargo_or_python_command(self):
        # The one allowed use is the toolchain warm-up, which starts nix.
        text = commands(WORKFLOW).replace("nix develop --command cargo --version", "")
        found = re.findall(r"\b(?:cargo|rustfmt|python3?)\s+[-\w./]+|scripts/\w+\.py", text)
        self.assertEqual(found, [])

    def test_each_job_matrix_entry_runs_the_script_with_its_name(self):
        checks = re.findall(r"- check: (\w+)", WORKFLOW)
        self.assertEqual(checks, ["lint", "test"])
        self.assertIn('scripts/check.sh "$CHECK"', WORKFLOW)
        self.assertIn("CHECK: ${{ matrix.check }}", WORKFLOW)
        self.assertIn("run: scripts/check.sh long", WORKFLOW)
        for part in checks + ["long"]:
            self.assertRegex(SCRIPT, rf"(?m)^\s+{part}\) {part} ;;")

    def test_each_edge_crate_is_a_workspace_member(self):
        crates = re.search(r"EDGE_CRATES=\((.*?)\)", SCRIPT).group(1).split()
        self.assertTrue(crates)
        for crate in crates:
            self.assertIn(f'"{crate}"', MEMBERS)


if __name__ == "__main__":
    unittest.main()
