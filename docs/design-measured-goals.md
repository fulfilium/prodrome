# Design: a goal keeps its own reading beside the work linked to it

This note was written with the change. For what was implemented, see
`SPEC.md` (section 7.6, "GROUP", and laws 244 to 246).

## The problem

A link makes a todo a member of the group of a goal. When the goal was no
group, `reading::link` evaluated the term of the goal once and stored the
number as the judged level of the new group. That keeps everything where a
person judged the level. Where the term computes the level from a
measurement, such as a `Curve` over a measured number, the link threw the
measurement away. The opposite order lost data too: a program that wrote a new
measurement as the spec of the goal replaced the group, and the links were
gone.

## 1. Meaning

A goal is a pair: its own reading, a term, and its edges, a list of members
with a weight and an offset. What the goal reads is a function of the two: the
`Mean` of the own reading and of one inner `Mean` of the edges. To set the own
reading is to replace the first half. To link is to change the second half.

The level of a goal is the own reading as a function from an instant to a
level. It is not a number.

## 2. Already there

The first row of a group with a judged level was a term, `Flat(J)`. Only the
type `Option<Level>` narrowed it. So the data model already held the fact, and
the change is to stop narrowing it. An `Option` is also not needed: the term
`Absent` is the own reading of a goal that has none, because a `Mean` does not
count a row that reads `∅`.

The registers already give the writer's own spec. `Reading.specs` carries it
to the reader, so that a write to a goal with a checklist or an outcome does
not have to take the group back out of the term that the fold builds around
it.

## 3. Law

- Law 244: a goal of the own reading `t` that gets links and loses them is
  the goal that it was, and it reads as `t`.
- Law 245: to set the own reading and to link commute.
- Law 246: the constant own reading is the judged level, and every stored
  group reads as before.

One correction to the first statement of law 244 was needed. A `Mean` counts no
value below 0.001. So a goal with no link reads `max(0.001, t)`, and not `t`,
where `t` is lower. The own reading that the goal gives back is `t` exactly. We
could store a goal with no link as the plain term `t`. We did not, because a
stored group with a judged level and no member is a goal today, and law 246
asks that it stays one. The term `t = Absent` has no goal without links: it
leaves neither half.

## 4. By construction

`Group` has no constructor that takes an own reading and gives a number back.
`Group::with_own` takes no edges, and `Group::with` takes no own reading, so
neither can change the other half. `Group::of_term` accepts a term only where
the group that it reads stores that same term, so no term is read as a group
that means something else. `goal::revised` is the one function that a writer
of a new level calls, and it copies the edges.

One rule stays with the caller. A program that writes a goal with
`mk_spec_revised` and a plain term still replaces both halves, because the
event states the whole spec. A register for each half would remove that rule
(see the last question below).

## 5. What goes

`Group::judged`, `Group::of_judged` and `Group::judging`, the parser branch for
a `Flat` row, `Stated::judge` in the command line, the evaluation of the goal
in `reading::link` that was stored as a level, and the public method
`Shape::term`.

## The questions of the change

**Is the judged row a term that happens to be constant?** Yes. See section 2.

**What is the stored form of a group with a measured own reading, and can the
readers of today read it?** It is
`Mean([(1, t), (1, Mean(edges, p))], p)`, the form of a judged level with `t`
in the place of `Flat(J)`. The format does not grow. An older reader reads the
event and gives the term the same value. It does not take the todo for a
group, so it lists the todo as a leaf. SPEC section 7.6 states this. The same
fact holds in the other direction: a term of this form that a writer stated
before the change now reads as a goal. `docs/UPGRADING.md` entry 11 gives the
example.

**What is the level of a goal for a caller that shows one?** It is the value
of `goal::levels` at the instant that the caller shows. The plan reads the own
reading at each of the seven instants of its horizon. The offset of a link is
one stored number, so `link` reads the level at the instant of the write. That
offset therefore depends on when the link was made. Law 245 holds for the edges
as values, and not for the offset that a writer computes from a move.

An own reading can refer to a todo that is a situation. The plan reads such a
reference as the situation is, and no planned action moves the own reading. A
situation that actions move is linked as a member.

**Do two writers conflict, where one sets the own reading and the other
links?** In the event model of today, yes. A `SpecRevised` event states the
whole spec, and the spec is one register, so two concurrent writes leave two
candidates. The todo is in conflict and reads the `Least` of the two. The
halves are not lost: `goal::spec_of` joins them, with the edges of every
candidate and the `Least` of the own readings, and the next write states the
result. One case is not the wanted one: a link that one writer removed comes
back, where the other writer did not see the removal.

Law 245 says that they should not conflict. What is missing is one register
for each half, or one register for each edge, so that two writes to different
halves are writes to different registers. That needs a new stored constructor
and a migration of each group. We did not add it here, because each law of
this change holds without it.
