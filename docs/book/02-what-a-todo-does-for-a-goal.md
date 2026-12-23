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
once, and it changes the level of a goal. For a piece of work, she needs to say
one thing: how well is the goal when it is done?

## One link

With light over the stove, and the same bad tap, the kitchen would be at 0.70.
Ada writes the work without a level, and then links it to the goal:

```console
$ prodrome init kitchen
$ cd kitchen
$ prodrome add cooking --body "The kitchen is a good place to cook" --priority 40 --at 2026-03-02
$ prodrome add lamp --body "Mend the lamp" --at 2026-03-02
$ prodrome link lamp cooking --done 0.7 --at 2026-03-02
```

The command `link` names the work first and the goal second. The option
`--done` holds the level of the goal when this work is done, and nothing else
has changed.

Then she thinks about the tap. With a good tap, and still no light, the kitchen
would also be at 0.70.

```console
$ prodrome add tap --body "Mend the tap" --at 2026-03-02
$ prodrome link tap cooking --done 0.7 --at 2026-03-02
$ prodrome list --at 2026-03-02
3 open at 2026-03-02T00:00:00 — standing behind every writer
0.400  cooking  The kitchen is a good place to cook
  ∅    lamp     Mend the lamp
  ∅    tap      Mend the tap
```

The sign `∅` stands where a todo has no level of its own. That is right for the
lamp and the tap. (The list cannot order them yet, because it does not know
what the kitchen is a part of. Chapter 3 adds that.)

## Two halves do not make a whole

Each repair takes the kitchen from 0.40 to 0.70. That is 0.30 more. What is the
level when both are done?

Ada's first thought is 0.40 + 0.30 + 0.30, which is 1. A perfect kitchen. But
she knows this kitchen. With light and water, it still has one drawer for three
people and an oven door that has to be held shut with a chair. It is good, and
not perfect.

She mends the lamp on Tuesday and the tap on Wednesday. The command `done` says
that a piece of work is finished:

```console
$ prodrome done lamp --at 2026-03-03
$ prodrome list --at 2026-03-03
2 open at 2026-03-03T00:00:00 — standing behind every writer
0.700  cooking  The kitchen is a good place to cook
  ∅    tap      Mend the tap
$ prodrome done tap --at 2026-03-04
$ prodrome list --at 2026-03-04
1 open at 2026-03-04T00:00:00 — standing behind every writer
0.850  cooking  The kitchen is a good place to cook
```

Nobody wrote a new level for the kitchen. The program worked it out from the
links: 0.70 after the lamp, and 0.85 after the tap. The tap added 0.15, and not
0.30.

<!-- curve: cooking from 2026-03-01 to 2026-03-07 -->
![The level of the kitchen is 0.40 from 2 March, 0.70 from 3 March and 0.85 from 4 March.](curves/cooking.svg)

Here is why. On Monday, 0.60 was missing from the kitchen, because 0.40 and
0.60 make 1. The lamp takes away 0.30 of that, which is one half. The program
does not keep "0.30 more". It keeps *one half of what is missing*. The tap is
also one half of what is missing. After the lamp, only 0.30 is missing, and one
half of 0.30 is 0.15.

| | missing before | takes away | missing after | level |
|---|---|---|---|---|
| Monday | | | 0.60 | 0.40 |
| the lamp, one half | 0.60 | 0.30 | 0.30 | 0.70 |
| the tap, one half | 0.30 | 0.15 | 0.15 | 0.85 |

This part of what is missing is called the *share* that the work closes. You
give the program a level, and it finds the share, because a level is easier to
picture.

## Why a share, and not points

It would be simpler to say that each repair is worth 0.30 points. There are
three reasons not to.

**Points go past full.** Say that a new shelf is also worth 0.30. Then three
jobs bring the kitchen to 1.30. There is no such kitchen. A share can never do
this. Whatever is missing, a half of it is not more than all of it. However
many jobs you link, the level comes closer to 1 and does not pass it.

**Help is worth less where less is missing.** The tap in a dark kitchen, and
the tap in a kitchen that is nearly right, are the same tap. But the second
kitchen needs it less. You know this from your own life: the first chair in an
empty room changes more than the sixth.

**The order must not matter.** If Ada mends the tap first and the lamp second,
the kitchen ends at 0.85 as well, since a half of a half is left in both cases.
So she can write down what each job does without knowing which one comes first.

There is one case that a share does not describe: two jobs that help only
together, such as a van and somebody to load it. Chapter 6 shows how to notice
it, and what to write.

## One job, one place

The lamp also hangs over the table where the three of them play cards. Does
"mend the lamp" need a second line for that? No. There is one lamp, and it is
mended once. Ada could give it a second link, to a goal such as "we spend
evenings together", with its own `--done`. The job is one todo, and what it is
worth follows from all the goals that it helps. When it is done, it is done for
every one of them.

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

The command `show` prints everything about one todo. The line `works for` gives
the level of the goal now, and the level when this work is done. Before you
look, work out on paper where the goal is when both pieces of work are done.
Which share does each one close, and what is left?
