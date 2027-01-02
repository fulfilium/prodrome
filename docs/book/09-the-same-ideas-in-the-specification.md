# 9. The same ideas in the words of the specification

Ben has used Ada's list for a week. Today he asks her where the numbers come
from. She could say that the program computes them. But a number that nobody
can check by hand is a number that you have to believe. So she takes a sheet of
paper, and the two of them compute one row of the list themselves.

This project has a text that describes exactly how each number is computed:
[SPEC.md](../../SPEC.md), the specification. It is written for people who build
programs, and it uses other words than this book. You know the ideas already.
In this chapter you meet the words.

## One number, by hand

Ada makes a small list for the purpose. Nothing in it changes with time, so
that the arithmetic stays short:

```console
$ prodrome init words
$ cd words
$ prodrome add cooking --body "We cook at home" --priority 40 --at 2026-03-02
$ prodrome add sleep --body "We sleep well" --priority 80 --at 2026-03-02
$ prodrome add flat --body "Our flat is a good place to live" --all-of cooking,sleep --at 2026-03-02
$ prodrome add lamp --body "Mend the lamp above the stove" --at 2026-03-02
$ prodrome link lamp cooking --done 0.7 --at 2026-03-02
$ prodrome list --at 2026-03-02
4 open at 2026-03-02T00:00:00 — standing behind every writer — priced against the root flat
0.632  lamp     Mend the lamp above the stove
0.991  sleep    We sleep well
0.400  cooking  We cook at home
0.469  flat     Our flat is a good place to live
```

Where does the number of the lamp come from? There are three steps.

**What the lamp costs.** Cooking is at 0.40, and with a working lamp it would be
at 0.70. So the broken lamp leaves 0.40 divided by 0.70 of it, which is about
0.57, and it takes the rest away. The program computed the same when Ada wrote
the link, and it stored this number:

```console
$ grep -oh "goal='cooking', left=[0-9.]*" -r objects
goal='cooking', left=0.5714285714285715
```

In the other direction, cooking without the cost of the lamp is 0.40 divided by
0.57. That is 0.70 again. A computer keeps numbers with a limited number of
digits, and the last digit is sometimes off by a little.

**The goal at the top.** The flat needs both of its members, so the program
takes a mean that listens mostly to the worst one. It raises each member to the
power of −4, takes the ordinary average, and goes back with the power of −¼.
The power of −4 makes a small number into a large one, and this is why the
worst member decides most of the average:

| | cooking | sleep | average | the flat |
|---|---|---|---|---|
| today | 0.40 → 39.1 | 0.80 → 2.4 | 20.8 | 0.47 |
| with the lamp | 0.70 → 4.2 | 0.80 → 2.4 | 3.3 | 0.74 |

**The price.** The program divides the flat of today by the flat with the lamp:
0.47 by 0.74 is about 0.63. That is the number in the list. If the lamp changed
nothing, the two would be the same, and the price would be 1. The more the work
does for the flat, the lower the price is, and the earlier it comes in the
list.

One thing is missing on this sheet. The program looks at the flat not only
today, but also in 1, 2, 4, 8, 16 and 32 days, and takes a mean of the seven.
The later days count less. Here, the flat is the same on all of them, so the
mean changes nothing. With a deadline or a decay, it does, as in [chapter
5](05-urgent-and-important.md).

Ada checks the second row of the table. She writes the lamp down as done, and
the flat has to be at about 0.74:

```console
$ prodrome done lamp --at 2026-03-03
$ prodrome list --at 2026-03-03
3 open at 2026-03-03T00:00:00 — standing behind every writer — priced against the root flat
0.850  cooking  We cook at home
0.940  sleep    We sleep well
0.742  flat     Our flat is a good place to live
```

Cooking has another number too, and it is not 0.70. No open work is left for
cooking, so the list no longer shows how well it is. It shows what all the rest
would be worth, if somebody found the work that brings cooking to 1.

## The words

The left column has the words of this book. The middle column has the words of
the specification. The last one says where to read. A *law* is a sentence in
section 9 that must hold for every store, and a test checks it with many random
examples.

| In this book | In the specification | Where |
|---|---|---|
| how well something is | its **fulfillment**. In a plan, the fulfillment of a goal is its **level** | §7, §7.6 |
| a shape over time | a **term** of the language FPL. `Flat` stays, `Decay` falls to a deadline, `Curve` follows points | §7 |
| a wait, a chore that repeats, a thing that is good for a while | the terms `After`, `Periodic`, and `Piecewise` with `Absent` | §7 |
| a goal, and what you say about it | a **situation**, and your **reading** of it | §7.6, law 215 |
| what a piece of work takes away while it is open | its **cost**, stored as the part that it leaves, `left` | §7.6, laws 287, 288 |
| what is missing that no job explains | 1 minus `R`, the level with all its work done | §7.6 |
| a group and its worst member | a `Mean` over references to other todos, with an exponent `p` | §7, law 204 |
| the price in the list | the **value of the plan** now, divided by its value with the work done | §7.6, laws 165, 207 |
| the last day of a piece of work | the **deadline** of its course. The work is partly fulfilled before it, and not at all after it | §7.6 |
| a correction that counts the work before it | a new reading, which corrects `R` | §7.6, law 215 |
| the old list that stays what it was | the **prefix** law | §9, law 2 |
| one thing that you wrote | an **event**, stored in an **object** that never changes | §3, §4 |
| two copies that meet | **replicas**. The meeting is the **join** of two sets of objects | §3, laws 33, 35 |
| two numbers for one thing, both kept | a **conflict**. The lower one counts, through the term `Least` | §6.4, law 34 |
| whom you believe | a **policy**. An event **binds**, or it only **claims** | §5, laws 11, 27 |

You can see several of these words in the output of `prodrome show`. For the
flat, the line `spec` is its term. The same text stands in the file that holds
what Ada wrote:

```console
$ grep -oh "Mean(.*p=-4.0)" -r objects
Mean(members=(Member(weight=1.0, term=Ref(todo='cooking')), Member(weight=1.0, term=Ref(todo='sleep'))), p=-4.0)
$ cd ..
```

Read it from the inside: two references, each with the weight 1, in a mean with
the exponent −4. It is the calculation from the sheet of paper, before anybody
puts in the numbers.

## What to read next

- If you want to know the exact words of a rule, read SPEC.md. Start with
  section 7.6, because it holds most of this book. Then read section 7 for the
  shapes, and section 6 for how a list comes out of what was written.
- If you want a shape that this book does not have, read [the list of all the
  forms](../kernel.md). It has a few that we left out, because most lists never
  need them. For example, `Within` does not look at one moment, but takes the
  mean of a shape over the days ahead. `Recur` starts a shape again each time
  that somebody takes care of a thing. Only a program can record that event,
  because no command writes it.
- If you want to know why the rules are as they are, read [the comparison of
  the plan model with the literature](../plan-model-sources.md). It names the
  books and papers that have the same ideas, and shows where the plan model
  differs.
- If you want to share a store, read [A store you can share
  later](../guide-a-store-you-can-share-later.md).
- If you write programs, read [the guide](../guide.md) for the parts of a
  store, and then this table.

| What your program needs | The function | What to know |
|---|---|---|
| the value of a shape at a moment | `fulfillment` in the crate `prodrome-fpl` | it gives no value for `Absent` |
| the reason for that value | `explain`, on a term that `chain::compile` has compiled | it names each part and its value, and it reports a wait for a todo that was cancelled |
| a curve to draw | `Objective::reading_series` | it finds the corners itself, so a jump is drawn as a jump |
| the next moment at which a value changes | `observe::next_change` | a program can sleep until then |
| the rows of the store, in the order of `prodrome list` | `view::entries`, then sort with `view::list_order` | crate `prodrome-reading` |
| a goal and its work | `groups::Plan::read_with` and `work::link` | crate `prodrome-reading` |

## Do it with your own list

Choose one row of your own list, a piece of work that is linked to a goal in
the group `life`, as the chain of the bicycle is. Look at what you need:

```console
$ prodrome show chain --store mine
$ prodrome show life --store mine
$ prodrome list --store mine
```

Take a sheet of paper. Take the two numbers in the line `holds down`, which are
the level of the goal now and with the work done. Under `waits on`, the group has the levels of its members. Compute
the group without the work, and with it. A member with an offset of 0.5 counts
as 0.5 plus half of its level. Divide. If your result is near the one in the
list, you know now how the program thinks. If it is not, look for a decay or a
deadline in the group, because the later days count too.

Then close the book, and look at the first thing in your list. You wrote the
numbers that put it there, and you can say why each one is what it is. Do that
thing first.
