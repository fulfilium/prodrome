# conformance/link.py — SPEC §7.2 vectors for `Ref` and `link`, in the grammar
# of §2, read through `tests/common/vectors.rs`'s VECTORS vocabulary. WRITTEN
# BY HAND from the laws, not generated: every value below is arithmetic a
# reader can redo. Frozen evidence: nothing under `cargo test` writes this
# file. `specs` is every todo's function, in one legacy store. Each case
# links its term as an anonymous term of that store, and gives the link's
# schedule of standings, one `Stretch` for each. `x` and `y` read each other
# at every instant, so both are on a loop: the case that reads `x` reads
# `∅` for it, and its `path` is the loop path from `x`. `z` is no todo of
# the store, so the case that reads it does not link.
Links(specs=(
Spec(todo='a', term='Flat(value=0.8)'),
Spec(todo='b', term="Curve(points=(CurvePoint(at=datetime(2026, 10, 1, 0, 0, 0), value=0.0, label=''), CurvePoint(at=datetime(2026, 10, 11, 0, 0, 0), value=1.0, label='')))"),
Spec(todo='c', term="Conj(terms=(Ref(todo='a'), Ref(todo='b')), p=-1.0)"),
Spec(todo='d', term="Piecewise(head=Ref(todo='c'), pieces=(Piece(at=datetime(2026, 10, 6, 0, 0, 0), term=Flat(value=1.0)),))"),
Spec(todo='e', term="After(event='a', anchor=datetime(2026, 10, 1, 0, 0, 0), term=Ref(todo='b'), pending=Flat(value=0.3), needs=None)"),
Spec(todo='x', term="Offset(delta=0.5, term=Ref(todo='y'))"),
Spec(todo='y', term="Conj(terms=(Flat(value=0.5), Ref(todo='x')), p=-4.0)"),
), env=(
Bound(todo='a', kind='Completed', at=datetime(2026, 10, 3, 0, 0, 0)),
), cases=(
LinkCase(term="Ref(todo='a')", standings=(Stretch(at=None, standing='term', linked='Flat(value=0.8)', unknown=()),), samples=(Sample(now=datetime(2026, 10, 1, 0, 0, 0), value=0.8),), path=None),
LinkCase(term="Ref(todo='b')", standings=(Stretch(at=None, standing='term', linked="Curve(points=(CurvePoint(at=datetime(2026, 10, 1, 0, 0, 0), value=0.0, label=''), CurvePoint(at=datetime(2026, 10, 11, 0, 0, 0), value=1.0, label='')))", unknown=()),), samples=(Sample(now=datetime(2026, 9, 20, 0, 0, 0), value=0.0), Sample(now=datetime(2026, 10, 6, 0, 0, 0), value=0.5), Sample(now=datetime(2026, 10, 20, 0, 0, 0), value=1.0)), path=None),
LinkCase(term="Ref(todo='c')", standings=(Stretch(at=None, standing='term', linked="Conj(terms=(Flat(value=0.8), Curve(points=(CurvePoint(at=datetime(2026, 10, 1, 0, 0, 0), value=0.0, label=''), CurvePoint(at=datetime(2026, 10, 11, 0, 0, 0), value=1.0, label='')))), p=-1.0)", unknown=()),), samples=(Sample(now=datetime(2026, 10, 1, 0, 0, 0), value=0.0019975031210986267), Sample(now=datetime(2026, 10, 6, 0, 0, 0), value=0.6153846153846154), Sample(now=datetime(2026, 10, 11, 0, 0, 0), value=0.8888888888888888)), path=None),
LinkCase(term="Ref(todo='d')", standings=(Stretch(at=None, standing='term', linked="Piecewise(head=Conj(terms=(Flat(value=0.8), Curve(points=(CurvePoint(at=datetime(2026, 10, 1, 0, 0, 0), value=0.0, label=''), CurvePoint(at=datetime(2026, 10, 11, 0, 0, 0), value=1.0, label='')))), p=-1.0), pieces=(Piece(at=datetime(2026, 10, 6, 0, 0, 0), term=Flat(value=1.0)),))", unknown=()),), samples=(Sample(now=datetime(2026, 10, 1, 0, 0, 0), value=0.0019975031210986267), Sample(now=datetime(2026, 10, 5, 0, 0, 0), value=0.5333333333333333), Sample(now=datetime(2026, 10, 6, 0, 0, 0), value=1.0)), path=None),
LinkCase(term="Ref(todo='e')", standings=(Stretch(at=None, standing='term', linked="After(event='a', anchor=datetime(2026, 10, 1, 0, 0, 0), term=Curve(points=(CurvePoint(at=datetime(2026, 10, 1, 0, 0, 0), value=0.0, label=''), CurvePoint(at=datetime(2026, 10, 11, 0, 0, 0), value=1.0, label=''))), pending=Flat(value=0.3), needs=None)", unknown=()),), samples=(Sample(now=datetime(2026, 10, 2, 0, 0, 0), value=0.3), Sample(now=datetime(2026, 10, 3, 0, 0, 0), value=0.0), Sample(now=datetime(2026, 10, 8, 0, 0, 0), value=0.5), Sample(now=datetime(2026, 10, 13, 0, 0, 0), value=1.0)), path=None),
LinkCase(term="Piecewise(head=Flat(value=0.1), pieces=(Piece(at=datetime(2026, 10, 2, 0, 0, 0), term=Ref(todo='d')),))", standings=(Stretch(at=None, standing='term', linked="Piecewise(head=Flat(value=0.1), pieces=(Piece(at=datetime(2026, 10, 2, 0, 0, 0), term=Conj(terms=(Flat(value=0.8), Curve(points=(CurvePoint(at=datetime(2026, 10, 1, 0, 0, 0), value=0.0, label=''), CurvePoint(at=datetime(2026, 10, 11, 0, 0, 0), value=1.0, label='')))), p=-1.0)), Piece(at=datetime(2026, 10, 6, 0, 0, 0), term=Flat(value=1.0))))", unknown=()),), samples=(Sample(now=datetime(2026, 10, 1, 0, 0, 0), value=0.1), Sample(now=datetime(2026, 10, 5, 0, 0, 0), value=0.5333333333333333), Sample(now=datetime(2026, 10, 7, 0, 0, 0), value=1.0)), path=None),
LinkCase(term='Offset(delta=0.5, term=Flat(value=0.2))', standings=(Stretch(at=None, standing='term', linked='Offset(delta=0.5, term=Flat(value=0.2))', unknown=()),), samples=(Sample(now=datetime(2026, 10, 1, 0, 0, 0), value=0.6),), path=None),
LinkCase(term="Ref(todo='z')", standings=(Stretch(at=None, standing='unknown', linked=None, unknown=('z',)),), samples=(), path=None),
LinkCase(term="Ref(todo='x')", standings=(Stretch(at=None, standing='term', linked='Absent()', unknown=()),), samples=(Sample(now=datetime(2026, 10, 1, 0, 0, 0), value=None),), path=LoopPath(todo='x', at=datetime(2026, 10, 1, 0, 0, 0), steps=(LoopStep(to='y', read='same-instant'), LoopStep(to='x', read='same-instant')))),
))
