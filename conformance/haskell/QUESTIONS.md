# Questions that SPEC.md leaves open

Each entry names the section, the readings that its text allows, and the
reading that this program takes. No entry was answered from the Rust code.

1. **Section 2, the print of a float.** The text asks for the shortest
   digits that parse back to the number. Several digit strings of one length
   can parse back. Either any of them is a print, or only the nearest to the
   number is. This program takes the nearest.
2. **Section 2, the arguments of a constructor.** The grammar gives the
   keyword form. Section 6 says that positional arguments of a term parse.
   The text does not say whether keywords in another order parse, or whether
   an integer parses in a field that holds a float. This program accepts
   both, and prints the canonical form.
3. **Section 2, the printable set.** The text says that an implementation
   must not take the set from the Unicode data that it links. Either the
   program must hold a copy of the table, or it must only be certain that the
   set is the fixed one. This program takes the set from the compiler, and
   refuses to run when the digest of the set is not the digest in the text.
4. **Section 7, the names of the fields.** The table writes `a` for a child
   term, and the prints have `term`. The text does not list the field names
   of each constructor. This program takes the names from the vector files.
