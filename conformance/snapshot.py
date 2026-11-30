# conformance/snapshot.py — the vector of a snapshot (SPEC §7.2, "A
# snapshot", and law 104), in the grammar of §2, read through
# `tests/common/vectors.rs`'s VECTORS vocabulary. WRITTEN BY HAND from the
# worked case of `docs/design-kernel-definitions.md`, section 6, not
# generated. The events are those of the first case of `define.py`, and the
# term is the expansion of `claim(0.7, 0.4)`: `or(s, not(u))` with each call
# replaced by its body, which a reader can redo from `bodies.py`. Its value,
# `1 − M_0(1 − 0.7, 0.4)` with `Conj`'s floor, is the value of `claim-9`
# in `define.py`. Frozen evidence: nothing under `cargo test` writes this
# file.
#
# Each case has two stores: the writer 0 writes to `claims`, and the writer
# 1 writes to `items`. The snapshot of `source`, a todo of `claims`, is read
# at `at` through both stores. It holds no reference and no call, and it
# prints as `term`. Read against no environment, the term gives each
# `Sample`. The snapshot is written in `items` as the price of `written`,
# at `at`. Then the `later` events are appended, and each `Priced` row is
# the row of `items`, read at its `at` with no other store under the
# reference policy that trusts every writer.
Snapshots(cases=(
SnapshotCase(why="The snapshot of claim-9 on 5 January, written in items as the price of item-3. claim-9 is the call claim(0.7, 0.4), so the snapshot is its 32-node expansion, with no call: items needs no Defined. On 1 February claim-9 is revised to claim(0.8, 0.4) and reads 0.717157287525381 from then on, as define.py gives it. item-3 does not follow: it reads 0.6535898384862245 on 10 January and on 1 March, with claims absent. Before its first event on 5 January, item-3 has no price and reads None.", events=(
Wrote(writer=0, event="Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')"),
Wrote(writer=0, event="Defined(name='or', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Conj(terms=(Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=0, sort='term'),)), Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Arg(index=1, sort='term'),))), p=0.0),)), note='')"),
Wrote(writer=0, event="Defined(name='claim', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67', args=(Flat(value=Arg(index=1, sort='unit')),)))), note='surety, usefulness')"),
Wrote(writer=0, event="SpecRevised(todo='claim-9', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', spec=Call(definition='8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a', args=(0.7, 0.4)), note='')"),
), source='claim-9', at=datetime(2027, 1, 5, 9, 0, 0), term="Gate(gate=Conj(terms=(Gate(gate=Flat(value=0.7), body=Offset(delta=-1.0, term=Flat(value=0.7))), Gate(gate=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4))), body=Offset(delta=-1.0, term=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4)))))), p=0.0), body=Offset(delta=-1.0, term=Conj(terms=(Gate(gate=Flat(value=0.7), body=Offset(delta=-1.0, term=Flat(value=0.7))), Gate(gate=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4))), body=Offset(delta=-1.0, term=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4)))))), p=0.0)))", samples=(
Sample(now=datetime(2027, 1, 1, 9, 0, 0), value=0.6535898384862245),
Sample(now=datetime(2027, 1, 10, 9, 0, 0), value=0.6535898384862245),
Sample(now=datetime(2027, 3, 1, 9, 0, 0), value=0.6535898384862245),
), written='item-3', later=(
Wrote(writer=0, event="SpecRevised(todo='claim-9', at=datetime(2027, 2, 1, 9, 0, 0), actor='ada', spec=Call(definition='8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a', args=(0.8, 0.4)), note='')"),
), reads=(
Priced(todo='item-3', at=datetime(2027, 1, 4, 9, 0, 0), value=None, finding=None),
Priced(todo='item-3', at=datetime(2027, 1, 10, 9, 0, 0), value=0.6535898384862245, finding=None),
Priced(todo='item-3', at=datetime(2027, 3, 1, 9, 0, 0), value=0.6535898384862245, finding=None),
)),
))
