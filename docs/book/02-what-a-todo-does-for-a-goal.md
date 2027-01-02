# 2. What a piece of work does for a goal

Ada shares a kitchen with two others. On Monday the 2nd of March, they agree
that it is not a good place to cook. The lamp over the stove is broken, so one
cooks in the dark. The tap gives a thin line of water, so it takes ten minutes
to fill a pot. They put the kitchen at 0.40.

Ada wants to write down two jobs: mend the lamp, and mend the tap. Which level
does "mend the lamp" have? The question makes no sense. A lamp that is not
mended is not good or bad by itself. It matters because of the kitchen.

So there are two kinds of things in her list. A *goal* is a state that she
wants, and it has a level. A *piece of work* is a thing that somebody does
once. As long as it is not done, it holds a goal down. For a piece of work, she
needs to say one thing: how well is the goal when it is done?

## One link

With light over the stove, and the same bad tap, the kitchen would be at 0.50.
Ada writes the work without a level, and then links it to the goal:

```console
$ prodrome init kitchen
$ cd kitchen
$ prodrome add cooking --body "The kitchen is a good place to cook" --priority 40 --at 2026-03-02
$ prodrome add lamp --body "Mend the lamp" --at 2026-03-02
$ prodrome link lamp cooking --done 0.5 --at 2026-03-02
```

The command `link` names the work first and the goal second. The option
`--done` holds the level of the goal when this work is done, and nothing else
has changed.

Then she thinks about the tap. With a good tap, and still no light, the kitchen
would also be at 0.50.

```console
$ prodrome add tap --body "Mend the tap" --at 2026-03-02
$ prodrome link tap cooking --done 0.5 --at 2026-03-02
$ prodrome list --at 2026-03-02
3 open at 2026-03-02T00:00:00 — standing behind every writer
0.400  cooking  The kitchen is a good place to cook
  ∅    lamp     Mend the lamp
  ∅    tap      Mend the tap
```

The sign `∅` stands where a todo has no level of its own. That is right for the
lamp and the tap. (The list cannot order them yet, because it does not know
what the kitchen is a part of. Chapter 3 adds that.)

## What is left when all of it is done

With the lamp, the kitchen goes from 0.40 to 0.50. So the broken lamp takes one
fifth of the kitchen away: four fifths of 0.50 is 0.40. The tap does the same.
The command `show` prints this for the goal:

```console
$ prodrome show cooking --at 2026-03-02 | grep -A 2 "held down"
held down  lamp: by 20.0%
           tap: by 20.0%
           no todo explains: 0.375
```

The last line says what is missing that neither of the two jobs explains. With
the lamp and the tap mended, the kitchen is at 0.625, so 0.375 is still
missing. Ada knows this kitchen, and she agrees. It has one drawer for three
people, and an oven door that has to be held shut with a chair.

She mends the lamp on Tuesday and the tap on Wednesday. The command `done` says
that a piece of work is finished:

```console
$ prodrome done lamp --at 2026-03-03
$ prodrome list --at 2026-03-03
2 open at 2026-03-03T00:00:00 — standing behind every writer
0.500  cooking  The kitchen is a good place to cook
  ∅    tap      Mend the tap
$ prodrome done tap --at 2026-03-04
$ prodrome list --at 2026-03-04
1 open at 2026-03-04T00:00:00 — standing behind every writer
0.625  cooking  The kitchen is a good place to cook
```

Nobody wrote a new level for the kitchen. The lamp does not hold it down any
more, and then the tap does not.

<!-- curve: cooking from 2026-03-01 to 2026-03-07 -->
![The level of the kitchen is 0.40 from 2 March, 0.50 from 3 March and 0.625 from 4 March.](curves/cooking.svg)

The whole model is in three sentences. A goal is at what it would be with its
open work done. Each open piece of work takes a part of that away. When the
work is done, it takes nothing away.

## Why a part, and not points

It would be simpler to say that each repair is worth 0.10 points. There are two
reasons not to.

**Points go past the ends.** Say that ten small things are wrong, and that each
one costs 0.15 points. Then the kitchen is below 0. There is no such kitchen.
With parts, each thing takes a part of what the others leave, so something is
always left.

**The order must not matter.** If Ada mends the tap first and the lamp second,
the kitchen ends at 0.625 as well. So she can write down what each job does
without knowing which one comes first.

A part also says that a job is worth more where the rest is good. The lamp
brought the kitchen from 0.40 to 0.50. The tap, which costs the same part,
brought it from 0.50 to 0.625, which is more. Good water is of little use in
the dark.

## A lack that you knew, and a lack that is new

On Thursday, Ada writes down the drawer. A second drawer would bring the
kitchen to 0.75. She knew about the missing drawer when she looked at the
kitchen on Monday, so the kitchen is not worse today than yesterday. She says
only the level with the work done:

```console
$ prodrome add drawer --body "Build a second drawer" --at 2026-03-05
$ prodrome link drawer cooking --done 0.75 --at 2026-03-05
$ prodrome show cooking --at 2026-03-05 | grep -A 1 "held down"
held down  drawer: by 16.7%
           no todo explains: 0.250
```

The goal stays at 0.625, and less is missing that no job explains.

On Friday, the door of the oven falls off. This is new. The kitchen is worse
than yesterday, and nobody changed a number yet. Ada says how well it is *now*:

```console
$ prodrome add oven --body "Repair the door of the oven" --at 2026-03-06
$ prodrome link oven cooking --now 0.5 --at 2026-03-06
$ prodrome list --at 2026-03-06
3 open at 2026-03-06T00:00:00 — standing behind every writer
0.500  cooking  The kitchen is a good place to cook
  ∅    drawer   Build a second drawer
  ∅    oven     Repair the door of the oven
$ prodrome show oven --at 2026-03-06 | grep "holds down"
holds down cooking: now 0.500, done 0.625
```

The goal falls, and with the door repaired it is back where it was. So each
link has two numbers, *now* and *done*. Say the one that changed in your head,
and the program keeps the other.

## Work that nobody will do

On Saturday they measure the wall. There is no room for a second drawer. Ada
cancels the work, and the program asks one question:

```console
$ prodrome cancel drawer --at 2026-03-07
prodrome: drawer holds down cooking: was there no fault, or will nobody do it? With --why no-fault each goal rises, and with --why nobody each goal stays where it is
```

Perhaps the work was a mistake: the old drawer is large enough, and nothing was
wrong. Then the kitchen is better than she thought. Or the lack is real, and
nobody will repair it. Then the kitchen stays as it is. Here it is the second:

```console
$ prodrome cancel drawer --why nobody --at 2026-03-07
$ prodrome show cooking --at 2026-03-07 | grep -A 1 "held down"
held down  oven: by 20.0%
           no todo explains: 0.375
```

The level is the same. What the drawer took away is now a part of what no job
explains.

## When the jobs promise too much

The three of them also play cards at the kitchen table. The chairs are loose,
and the table is not level. They put the evenings at 0.40. Ada thinks that
glued chairs bring them to 0.80, and writes it. Then she thinks the same of the
table:

```console
$ prodrome add cards --body "We like to play cards here" --priority 40 --at 2026-03-08
$ prodrome add chairs --body "Glue the chairs" --at 2026-03-08
$ prodrome add table --body "Level the table" --at 2026-03-08
$ prodrome link chairs cards --done 0.8 --at 2026-03-08
$ prodrome link table cards --done 0.8 --at 2026-03-08
$ prodrome show chairs --at 2026-03-08 | grep "holds down"
holds down cards: now 0.400, done 0.500
```

If each of the two jobs doubles the level, both together bring it to 1.60. No
evening is that good. The program keeps the number that Ada said last, and
makes the other job smaller, so that both together come to 1. It prints the new
numbers when she writes the link. They are a question to her: which of the two
did she judge too high?

There is one case that a link does not describe: two jobs that help only
together, such as a van and somebody to load it. Chapter 6 shows how to notice
it, and what to write.

## One job, one place

The lamp also hangs over the table where the three of them play cards. Does
"mend the lamp" need a second line for that? No. There is one lamp, and it is
mended once. Ada could give it a second link, to the goal `cards`, with its own
`--done`. The job is one todo, and what it is worth follows from all the goals
that it holds down. When it is done, it is done for every one of them.

This also means that you do not divide a job among its goals. If the lamp helps
the evenings, that takes nothing away from the cooking.

```console
$ cd ..
```

## Do it with your own work

Go to your own store. Take the goal with the lowest level, and think of one
piece of work that would help it.

1. Say this sentence aloud: "If only this is done, and nothing else changes,
   then the goal is at ...". The word "only" is there because it is easy to
   picture everything else done as well.
2. Add the work without a level, and link it. The level after `--done` must be
   higher than the level of the goal now. If it is not, the work does not help
   this goal.
3. Do the same for a second piece of work.

For the bicycle of chapter 1, it looks like this:

```console
$ cd mine
$ prodrome add chain --body "Oil the chain of the bicycle"
$ prodrome link chain bicycle --done 0.8
$ prodrome show chain
$ cd ..
```

The command `show` prints everything about one todo. The line `holds down` gives
the level of the goal now, and the level when this work is done. Before you
look, work out on paper where the goal is when both pieces of work are done.
Multiply the level now by what the first one brings, and then by what the
second one brings. Is the result above 1? Then look at your two numbers again.
