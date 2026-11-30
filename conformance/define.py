# conformance/define.py — vectors for definitions as events and the
# readings that call them (SPEC §4, "The schema of definitions", §7.5, "The
# bodies of a prodrome", and laws 2 and 118), in the grammar of §2, read
# through `tests/common/vectors.rs`'s VECTORS vocabulary. WRITTEN BY HAND
# from the laws, not generated. The bodies and their hashes are those of
# `bodies.py`, and the hash of `Flat(value=Arg(index=0, sort='unit'))` is the
# hash of its layer in the body of `claim` there. Every value below is in
# `bodies.py` or is arithmetic that a reader can redo. Frozen evidence:
# nothing under `cargo test` writes this file.
#
# Each case is a store of todos with definitions, with one genesis. Each
# `Wrote` is an append by the replica of its `writer`, which holds only its
# own appends until every replica receives everything that every other
# holds. Then each `Priced` row is read at its `at` under the reference
# policy with `untrusted` on its roster: its value, or the finding of the
# call that keeps the row from linking. Each `Named` gives the hashes of the
# bodies that the register of the name reads, confirmed and claimed.
Defines(untrusted=('triage',), cases=(
DefineCase(why="The three bodies of the design note's section 6, defined by events, and claim-9 priced by two calls of claim. Read as of an instant before its first write, claim-9 has no price and reads None.", events=(
Wrote(writer=0, event="Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
Wrote(writer=0, event="Defined(name='or', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Conj(terms=(Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=0, sort='term'),)), Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=1, sort='term'),))), p=0.0),)), note='')"),
Wrote(writer=0, event="Defined(name='claim', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Flat(value=Arg(index=1, sort='unit')),)))), note='surety, usefulness')"),
Wrote(writer=0, event="SpecRevised(todo='claim-9', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', spec=Call(definition='8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a', args=(0.7, 0.4)), note='')"),
Wrote(writer=0, event="SpecRevised(todo='claim-9', at=datetime(2027, 2, 1, 9, 0, 0), actor='ada', spec=Call(definition='8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a', args=(0.8, 0.4)), note='')"),
), reads=(
Priced(todo='claim-9', at=datetime(2027, 1, 1, 9, 0, 0), value=None, finding=None),
Priced(todo='claim-9', at=datetime(2027, 1, 10, 9, 0, 0), value=0.6535898384862245, finding=None),
Priced(todo='claim-9', at=datetime(2027, 2, 10, 9, 0, 0), value=0.717157287525381, finding=None),
), names=(
Named(name='claim', confirmed=('8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a',), claimed=('8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a',)),
Named(name='not', confirmed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',), claimed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',)),
Named(name='or', confirmed=('607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e',), claimed=('607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e',)),
)),
DefineCase(why="A call of or, whose body the store does not hold: its row does not link, and the row of a Flat reads its value.", events=(
Wrote(writer=0, event="Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
Wrote(writer=0, event="SpecRevised(todo='x', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Call(definition='607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e', args=(Flat(value=0.7), Flat(value=0.4))), note='')"),
Wrote(writer=0, event="SpecRevised(todo='y', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Flat(value=0.3), note='')"),
), reads=(
Priced(todo='x', at=datetime(2027, 1, 10, 9, 0, 0), value=None, finding='definition not held: 607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e'),
Priced(todo='y', at=datetime(2027, 1, 10, 9, 0, 0), value=0.3, finding=None),
), names=(
Named(name='not', confirmed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',), claimed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',)),
)),
DefineCase(why="The events of the case before, and a Defined of or dated later than every reading: x reads or(0.7, 0.4) = 1 - M_0(0.3, 0.6) at every instant, and y reads as before (law 2).", events=(
Wrote(writer=0, event="Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
Wrote(writer=0, event="SpecRevised(todo='x', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Call(definition='607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e', args=(Flat(value=0.7), Flat(value=0.4))), note='')"),
Wrote(writer=0, event="SpecRevised(todo='y', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Flat(value=0.3), note='')"),
Wrote(writer=0, event="Defined(name='or', at=datetime(2027, 3, 1, 9, 0, 0), actor='ada', body=Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Conj(terms=(Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=0, sort='term'),)), Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=1, sort='term'),))), p=0.0),)), note='')"),
), reads=(
Priced(todo='x', at=datetime(2027, 1, 10, 9, 0, 0), value=0.5757359312880714, finding=None),
Priced(todo='y', at=datetime(2027, 1, 10, 9, 0, 0), value=0.3, finding=None),
), names=(
Named(name='not', confirmed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',), claimed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',)),
Named(name='or', confirmed=('607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e',), claimed=('607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e',)),
)),
DefineCase(why="A number where not takes a term: the call does not fit, and its row does not link.", events=(
Wrote(writer=0, event="Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
Wrote(writer=0, event="SpecRevised(todo='z', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(0.5,)), note='')"),
), reads=(
Priced(todo='z', at=datetime(2027, 1, 10, 9, 0, 0), value=None, finding='the call does not fit definition 1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67: argument 0 is not of sort term'),
), names=(
Named(name='not', confirmed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',), claimed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',)),
)),
DefineCase(why="The least of a call whose body the store does not hold and a Flat does not link: the leaf of the call is an error, never a value that Least passes over.", events=(
Wrote(writer=0, event="Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
Wrote(writer=0, event="SpecRevised(todo='w', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Least(terms=(Call(definition='f92d61e2375c56f1a70d50bdc93af787a342aba9c0e03bc91e5a9150d8260126', args=(Flat(value=0.5),)), Flat(value=0.2))), note='')"),
), reads=(
Priced(todo='w', at=datetime(2027, 1, 10, 9, 0, 0), value=None, finding='definition not held: f92d61e2375c56f1a70d50bdc93af787a342aba9c0e03bc91e5a9150d8260126'),
), names=(
Named(name='not', confirmed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',), claimed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',)),
)),
DefineCase(why="Two writers define or without seeing each other, with two bodies: the register of or reads both, a conflict. A call holds a hash, so each call reads its own body. A Defined by triage, whom the policy does not trust, is a claim: the confirmed register of d1 is unwritten, and a call of d1 = not(not(x)) reads its body.", events=(
Wrote(writer=0, event="Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
Wrote(writer=0, event="Defined(name='or', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Conj(terms=(Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=0, sort='term'),)), Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=1, sort='term'),))), p=0.0),)), note='')"),
Wrote(writer=1, event="Defined(name='or', at=datetime(2027, 1, 4, 9, 0, 0), actor='ben', body=Flat(value=Arg(index=0, sort='unit')), note='')"),
Wrote(writer=1, event="Defined(name='d1', at=datetime(2027, 1, 4, 9, 0, 0), actor='triage', body=Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=0, sort='term'),)),)), note='')"),
Wrote(writer=0, event="SpecRevised(todo='p', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Call(definition='f3132cef89edd0dd0bc5886b908fc49c055e31fa5849162aa4abef3878eca23f', args=(0.25,)), note='')"),
Wrote(writer=0, event="SpecRevised(todo='q', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Call(definition='607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e', args=(Flat(value=0.7), Flat(value=0.4))), note='')"),
Wrote(writer=0, event="SpecRevised(todo='r', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Call(definition='b804d11a3d37733d36f4d22975c7b2e198680cf811d18a38c4fa4f820e0113ab', args=(Flat(value=0.25),)), note='')"),
), reads=(
Priced(todo='p', at=datetime(2027, 1, 10, 9, 0, 0), value=0.25, finding=None),
Priced(todo='q', at=datetime(2027, 1, 10, 9, 0, 0), value=0.5757359312880714, finding=None),
Priced(todo='r', at=datetime(2027, 1, 10, 9, 0, 0), value=0.25, finding=None),
), names=(
Named(name='d1', confirmed=(), claimed=('b804d11a3d37733d36f4d22975c7b2e198680cf811d18a38c4fa4f820e0113ab',)),
Named(name='not', confirmed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',), claimed=('1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67',)),
Named(name='or', confirmed=('607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e', 'f3132cef89edd0dd0bc5886b908fc49c055e31fa5849162aa4abef3878eca23f'), claimed=('607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e', 'f3132cef89edd0dd0bc5886b908fc49c055e31fa5849162aa4abef3878eca23f')),
)),
), unread=(
Unread(why="A Defined whose name is 64 lowercase hex characters is no event, although the text is an identifier: a reader reads such a text in Call(definition=...) and in --call as the hash of a body, so a word never has that form (SPEC §4, \"The schema of definitions\"). Here the name is the hash of the body Flat(value=Arg(index=0, sort='unit')) of the case of two writers, and the body is not's, so a reader that took the name for a hash would call another body.", event="Defined(name='f3132cef89edd0dd0bc5886b908fc49c055e31fa5849162aa4abef3878eca23f', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
))
