# conformance/costs.py — `CostRevised` and `GoalRead` (SPEC §4) and their
# registers (SPEC §6, "The todo schema's registers"; law 287), in the grammar
# of §2, read through `tests/common/vectors.rs`'s VECTORS vocabulary by
# `registers.rs::the_costs_vectors_read_as_frozen`. Frozen evidence: nothing
# under `cargo test` writes this file. A person wrote each row by hand.
#
# A print row holds an event as text. Where the parse takes the text,
# `canonical` is the print of the event, and `says` is None. Where the parse
# refuses the text, `canonical` is None, and `says` is a word that the
# refusal contains.
#
# A fold row holds the events of one todo, `alpha`, in the order written.
# Each write has the indexes of the earlier writes that it depends on, as
# the heads of the todo when the writer wrote it. `candidates` are two kinds
# of text, sorted. `Cost(goal, left)` is what `alpha` leaves of a goal at
# `at`. `Seen(spec, over)` is a reading of `alpha` in force at `at`, with what
# each todo left of it; `over` is empty for a `SpecRevised`.
CostsVectors(prints=(
CostPrint(why='a cost: nothing done, a half of the goal is left', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.5, note='no heating')", canonical="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.5, note='no heating')", says=None),
CostPrint(why='the number 1 takes a cost away', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=1.0, note='')", canonical="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=1.0, note='')", says=None),
CostPrint(why='a missing note reads as the empty note, and the print holds it', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.25)", canonical="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.25, note='')", says=None),
CostPrint(why='a cost that leaves nothing is refused: no reading could be divided by it', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.0, note='')", canonical=None, says='leaves'),
CostPrint(why='a cost below 0 is refused', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=-0.5, note='')", canonical=None, says='leaves'),
CostPrint(why='a cost above 1 is refused: an open todo raises no goal', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=1.5, note='')", canonical=None, says='leaves'),
CostPrint(why='a todo that costs itself is refused', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='alpha', left=0.5, note='')", canonical=None, says='itself'),
CostPrint(why='a goal that is not a todo id is refused', text="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='Beta', left=0.5, note='')", canonical=None, says='todo id'),
CostPrint(why='a reading over two todos, sorted by todo', text="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 0.5), ('gamma', 0.75)), note='cold')", canonical="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 0.5), ('gamma', 0.75)), note='cold')", says=None),
CostPrint(why='a reading over a todo that was done', text="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 1.0),))", canonical="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 1.0),), note='')", says=None),
CostPrint(why='a reading over no todo is refused: it is a SpecRevised', text="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(), note='')", canonical=None, says='SpecRevised'),
CostPrint(why='a reading over a todo that left nothing is refused', text="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 0.0),), note='')", canonical=None, says='leaves'),
CostPrint(why='todos out of order are refused: a map has one print', text="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('gamma', 0.5), ('beta', 0.5)), note='')", canonical=None, says='sorted'),
CostPrint(why='one todo twice is refused', text="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 0.5), ('beta', 0.75)), note='')", canonical=None, says='sorted'),
), folds=(
CostFold(why='a todo that no revision wrote costs nothing', events=(CostWrite(event="Created(todo='alpha', at=datetime(2026, 10, 1, 9, 0, 0), actor='ada', text='fix the leak', note='')", deps=()),), at=datetime(2026, 10, 2, 0, 0, 0), candidates=()),
CostFold(why='each goal has its own register', events=(CostWrite(event="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.5, note='')", deps=()), CostWrite(event="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 13, 0, 0), actor='ada', goal='gamma', left=0.75, note='')", deps=(0,))), at=datetime(2026, 10, 2, 0, 0, 0), candidates=("Cost(goal='beta', left=0.5)", "Cost(goal='gamma', left=0.75)")),
CostFold(why='a revision over the first replaces it, also with a smaller number', events=(CostWrite(event="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.5, note='')", deps=()), CostWrite(event="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 13, 0, 0), actor='ada', goal='beta', left=0.25, note='')", deps=(0,))), at=datetime(2026, 10, 2, 0, 0, 0), candidates=("Cost(goal='beta', left=0.25)",)),
CostFold(why='of two revisions written over the same heads, the one that leaves more is in force', events=(CostWrite(event="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', goal='beta', left=0.75, note='')", deps=()), CostWrite(event="CostRevised(todo='alpha', at=datetime(2026, 10, 1, 13, 0, 0), actor='bob', goal='beta', left=0.25, note='')", deps=())), at=datetime(2026, 10, 2, 0, 0, 0), candidates=("Cost(goal='beta', left=0.75)",)),
CostFold(why='a revision that is not yet written at the moment of the read is not in force', events=(CostWrite(event="CostRevised(todo='alpha', at=datetime(2026, 10, 3, 12, 0, 0), actor='ada', goal='beta', left=0.5, note='')", deps=()),), at=datetime(2026, 10, 2, 0, 0, 0), candidates=()),
CostFold(why='a reading over todos replaces the spec before it', events=(CostWrite(event="SpecRevised(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.5), note='')", deps=()), CostWrite(event="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 13, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 0.5),), note='')", deps=(0,))), at=datetime(2026, 10, 2, 0, 0, 0), candidates=("Seen(spec=Flat(value=0.25), over=(('beta', 0.5),))",)),
CostFold(why='a spec replaces the reading before it', events=(CostWrite(event="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 0.5),), note='')", deps=()), CostWrite(event="SpecRevised(todo='alpha', at=datetime(2026, 10, 1, 13, 0, 0), actor='ada', spec=Flat(value=0.5), note='')", deps=(0,))), at=datetime(2026, 10, 2, 0, 0, 0), candidates=("Seen(spec=Flat(value=0.5), over=())",)),
CostFold(why='two readings written over the same heads are both in force, each with its todos', events=(CostWrite(event="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', spec=Flat(value=0.25), over=(('beta', 0.5),), note='')", deps=()), CostWrite(event="GoalRead(todo='alpha', at=datetime(2026, 10, 1, 13, 0, 0), actor='bob', spec=Flat(value=0.25), over=(('gamma', 0.5),), note='')", deps=())), at=datetime(2026, 10, 2, 0, 0, 0), candidates=("Seen(spec=Flat(value=0.25), over=(('beta', 0.5),))", "Seen(spec=Flat(value=0.25), over=(('gamma', 0.5),))")),
))
