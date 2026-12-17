#!/usr/bin/env python3
"""Check `scripts/law_numbers.py`: which faults of numbering it finds in a
section 9, and which citations it reads. Run it from the repository root:

    python3 scripts/test_law_numbers.py
"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import law_numbers  # noqa: E402


def spec(*sections):
    return "\n".join(["# Spec", "## 9. Laws", "", *sections, "## 10. Non-goals", ""])


def law(number):
    return f"{number}. **Law.** Text.\n"


class Numbering(unittest.TestCase):
    def problems(self, *sections):
        return law_numbers.spec_problems(spec(*sections))

    def test_numbers_that_rise_by_one_are_no_fault(self):
        self.assertEqual(self.problems(law(1), law(2), law(3)), [])

    def test_a_number_used_twice(self):
        found = self.problems(law(1), law(2), law(2))
        self.assertTrue(any("numbered twice" in p for p in found), found)

    def test_a_number_out_of_order(self):
        found = self.problems(law(1), law(3), law(2))
        self.assertTrue(any("law 2 follows law 3" in p for p in found), found)

    def test_a_gap(self):
        found = self.problems(law(1), law(2), law(5))
        self.assertTrue(any("[3, 4] are missing" in p for p in found), found)

    def test_a_reserved_gap_is_no_fault(self):
        self.assertEqual(self.problems(law(99), "Words.\n", law(105)), [])

    def test_a_list_that_renders_another_number(self):
        found = self.problems(law(1), law(2), law(40), law(3))
        self.assertTrue(any("law 40 renders as 3" in p for p in found), found)

    def test_a_paragraph_starts_a_new_list_at_its_number(self):
        found = self.problems(law(1), "Some words.\n", law(2), law(3))
        self.assertEqual(found, [])

    def test_a_wrapped_line_that_starts_with_a_number_and_a_dot(self):
        found = self.problems(law(1), "Words of\n2. a sentence.\n", law(2))
        self.assertTrue(found, found)


class Citations(unittest.TestCase):
    def numbers(self, text):
        return [n for _, n in law_numbers.citations(text)]

    def test_one_law(self):
        self.assertEqual(self.numbers("as law 7 says"), [7])
        self.assertEqual(self.numbers("Law 26: commutative"), [26])

    def test_a_list_of_laws(self):
        self.assertEqual(self.numbers("laws 7, 9 and 12"), [7, 9, 12])

    def test_a_range_of_laws(self):
        self.assertEqual(self.numbers("laws 88 to 91"), [88, 89, 90, 91])
        self.assertEqual(self.numbers("Laws 10–12"), [10, 11, 12])

    def test_a_citation_in_a_test_name(self):
        self.assertEqual(self.numbers("fn breaks_law_1()"), [1])

    def test_a_citation_across_a_line_break_in_a_comment(self):
        self.assertEqual(self.numbers("/// as law\n/// 46 says"), [46])
        self.assertEqual(self.numbers("costs of law\n46. They"), [46])

    def test_a_word_that_ends_in_law_is_no_citation(self):
        self.assertEqual(self.numbers("a bylaw 7 and a flaw 8"), [])

    def test_the_line_of_a_citation(self):
        self.assertEqual(law_numbers.citations("a\nb law 3"), [(2, 3)])


class Unheld(unittest.TestCase):
    def test_a_citation_of_a_number_that_no_law_holds(self):
        found = law_numbers.text_problems({1, 2}, "a.rs", "x\n// law 2, law 3")
        self.assertEqual(found, ["a.rs:2: law 3 does not exist"])

    def test_a_reserved_number_may_be_cited(self):
        held = {1} | law_numbers.RESERVED
        self.assertEqual(law_numbers.text_problems(held, "a.rs", "law 100"), [])

    def test_the_repository_has_no_fault(self):
        text = Path("SPEC.md").read_text()
        self.assertEqual(law_numbers.spec_problems(text), [])
        self.assertEqual(
            law_numbers.citation_problems(text, law_numbers.tracked_files()), []
        )


class Tests(unittest.TestCase):
    """Each live law names a test that a file defines."""

    DEFINED = {"core/tests/all/dag.rs": "fn a_kept_fact_is_the_fresh_one() {}"}

    def problems(self, *sections):
        return law_numbers.test_problems(spec(*sections), self.DEFINED)

    def test_a_law_that_names_nothing_and_a_test_that_no_file_defines(self):
        found = self.problems(
            law(1),
            "2. **Law.** Text.\n   `dag.rs::tests::a_kept_fact_is_the_fresh_one`.\n",
            "3. **Law.** Text.\n   `dag.rs::tests::no_such_test`.\n",
            "4. **Retired.** Law 2 holds it.\n",
        )
        self.assertEqual(
            found,
            [
                "SPEC.md: law 1 names no test or vector",
                "SPEC.md: law 3 names dag.rs::no_such_test, which no file defines",
            ],
        )

    def test_the_repository_names_a_test_for_each_live_law(self):
        text = Path("SPEC.md").read_text()
        rust = {
            n: Path(n).read_text()
            for n in law_numbers.tracked_files()
            if n.endswith(".rs")
        }
        self.assertEqual(law_numbers.test_problems(text, rust), [])


if __name__ == "__main__":
    unittest.main()
