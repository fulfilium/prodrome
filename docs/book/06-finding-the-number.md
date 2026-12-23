# 6. Finding the number

Ada moves to another flat on the 26th of September. It is the 7th. She has
five things to do on a scrap of paper: book the van, clean the oven, pack
the kitchen, move the electricity contract, and find a home for the big
plants. She wants the list to say which one comes first. For that, she has
to write numbers, and nobody has told her what they are.

This chapter is about how a person finds them. It follows Ada twice, from a
blank page to a list in the right order. She gets it wrong several times on
the way, and each wrong try shows a question that she had not asked.

## The first try: how much do I dread it?

Ada gives each thing the number that comes to mind. She hates the oven, so it
gets the lowest. The plants are a pleasant problem, so they get the highest.

```console
$ prodrome init flat-1
$ cd flat-1
$ prodrome add van --body "Book the van" --priority 40 --at 2026-09-07
$ prodrome add oven --body "Clean the oven" --priority 15 --at 2026-09-07
$ prodrome add kitchen --body "Pack the kitchen" --priority 30 --at 2026-09-07
$ prodrome add power --body "Move the electricity contract" --priority 50 --at 2026-09-07
$ prodrome add plants --body "Find a home for the big plants" --priority 60 --at 2026-09-07
$ prodrome list --at 2026-09-07
5 open at 2026-09-07T00:00:00 — standing behind every writer
0.150  oven     Clean the oven
0.300  kitchen  Pack the kitchen
0.400  van      Book the van
0.500  power    Move the electricity contract
0.600  plants   Find a home for the big plants
$ cd ..
```

The list tells her to clean the oven today. She imagines doing that and
nothing else until the 26th: a clean oven, and no van in the street. The
list is wrong.

She looks for the reason, and finds it in the question that she answered.
She was asked how well something is. She answered how she feels about a piece
of work. A feeling about work says little about what the work is for. A chore
can be hateful and change almost nothing, and a phone call of five minutes
can decide the whole day.

## Four questions

So Ada stops asking about the work, and asks these four questions instead.

1. **What goes well or badly here, and what do 0 and 1 look like?** The
   answer is a state of the world, such as "our things are in the new flat",
   and not a piece of work. This is a goal. Say in words what 0 is and what 1
   is. Use the same scale for every goal: 0 is "the whole thing failed for
   me", and 1 is "I want nothing more here".
2. **How well is it now, if nobody does anything more?** This is the
   `--priority` of the goal, in hundredths.
3. **How well is it if only this one piece of work is done?** Everything else
   stays as it is today. This is `--done` of the link.
4. **What is the last day on which doing it still helps, and how well is the
   goal if that day passes?** This is the `--deadline` of the todo and
   `--missed` of the link. Many pieces of work have no such day. Then there
   is nothing to write.

Then she makes one check, which is as important as the questions:

> Look at the first two things on the list. If you could do only one of them
> today, which one would you be sorrier to leave?

If your answer is not the first of the list, then one of the numbers does not
say what you believe. Do not push the number until the list looks right.
Find the question that has the wrong answer. A number that you push only for
the order is wrong again next week, because it no longer describes anything.

## The second try: goals first

Ada starts a new page. Three things can go well or badly: their belongings
get to the new flat, the landlord returns the deposit, and the new flat
becomes a home. She writes how well each one is today, and joins them in one
group, as in chapter 3.

```console
$ prodrome init flat-2
$ cd flat-2
$ prodrome add moved --body "Our things are in the new flat" --priority 20 --at 2026-09-07
$ prodrome add deposit --body "The landlord returns the deposit" --priority 10 --at 2026-09-07
$ prodrome add settled --body "The new flat is a home" --priority 40 --at 2026-09-07
$ prodrome add home --body "The move goes well" --all-of moved,deposit,settled --at 2026-09-07
```

The five pieces of work get no number of their own. Each one gets a link that
says what it does for a goal.

```console
$ prodrome add van --body "Book the van" --at 2026-09-07
$ prodrome add oven --body "Clean the oven" --at 2026-09-07
$ prodrome add kitchen --body "Pack the kitchen" --at 2026-09-07
$ prodrome add power --body "Move the electricity contract" --at 2026-09-07
$ prodrome add plants --body "Find a home for the big plants" --at 2026-09-07
$ prodrome link van moved --done 0.9 --at 2026-09-07
$ prodrome link kitchen moved --done 0.8 --at 2026-09-07
$ prodrome link oven deposit --done 0.7 --at 2026-09-07
$ prodrome link power settled --done 0.8 --at 2026-09-07
$ prodrome link plants settled --done 0.45 --at 2026-09-07
$ prodrome list --at 2026-09-07
9 open at 2026-09-07T00:00:00 — standing behind every writer — priced against the root home
0.500  oven     Clean the oven
0.985  van      Book the van
0.985  kitchen  Pack the kitchen
0.999  power    Move the electricity contract
1.000  plants   Find a home for the big plants
0.100  deposit  The landlord returns the deposit
0.130  home     The move goes well
0.200  moved    Our things are in the new flat
0.400  settled  The new flat is a home
```

The oven is first again, although Ada wrote no feeling this time. She asks
the check question. The oven or the van? She would be much sorrier to leave
the van. So one answer is wrong, and she goes through them.

**Question 1 was answered on two scales.** The deposit is at 0.10. Ada chose
it because the oven is very dirty and the landlord will keep most of the
money. That is a true answer to "how likely is it that I see the deposit?".
But the number stands beside `moved` at 0.20, and there 0 means that they
sleep on the floor with no belongings. She puts the two side by side: "Would
I rather lose the deposit, or have our things stuck in the old flat?" She
would rather lose the deposit, and it is not close. On the scale where 0 is
"the move failed for me", a lost deposit is annoying and no more: 0.55. With
a clean oven it is 0.90.

```console
$ prodrome revise deposit --priority 55 --at 2026-09-07T10:00:00
$ prodrome link oven deposit --done 0.9 --at 2026-09-07T10:00:00
$ prodrome list --at 2026-09-07T10:00:00
9 open at 2026-09-07T10:00:00 — standing behind every writer — priced against the root home
0.526  van      Book the van
0.528  kitchen  Pack the kitchen
0.986  power    Move the electricity contract
0.995  plants   Find a home for the big plants
0.996  oven     Clean the oven
0.550  deposit  The landlord returns the deposit
0.258  home     The move goes well
0.200  moved    Our things are in the new flat
0.400  settled  The new flat is a home
```

The van is first now, and the kitchen is close behind it. Ada nearly stops
here. But the second half of the check is to ask what happens after the first
thing. She copies the store, because a store is a directory of files, and
marks the van as done in the copy only.

```console
$ cp -r . ../flat-2-if
$ prodrome done van --store ../flat-2-if --at 2026-09-08
$ prodrome list --store ../flat-2-if --at 2026-09-08
8 open at 2026-09-08T00:00:00 — standing behind every writer — priced against the root home
0.733  power    Move the electricity contract
0.920  plants   Find a home for the big plants
0.951  oven     Clean the oven
0.998  kitchen  Pack the kitchen
0.550  deposit  The landlord returns the deposit
0.491  home     The move goes well
0.900  moved    Our things are in the new flat
0.400  settled  The new flat is a home
$ cd ..
```

With the van booked, the list shows that packing the kitchen changes almost
nothing, and that `moved` is at 0.90. No box is packed. A van would come on
the 26th and leave empty.

**Question 3 was answered with too much in mind.** When Ada wrote `--done
0.9` for the van, she saw the van drive off with everything in it. In that
picture, somebody had packed. When she wrote 0.8 for the kitchen, somebody
had booked a van. This is the most common mistake with a link: a person
pictures the happy end, and the happy end contains all the other work too.

The word "only" repairs it. With only a van, and not one box packed, are
their things in the new flat? No: about 0.25. With only boxes, and no van? No
again. When neither of two pieces of work helps alone, they serve two
different goals, and both goals must go well. `moved` was two goals under
one name: somebody carries the things, and the things are in boxes.

## The third try: one goal for each thing that can fail

Ada also asks question 4 now, which she had skipped. The van firm needs to
know by the 14th. After that day, she has to ask friends with cars, and she
puts that at 0.10. The electricity firm needs ten days, so the last day is
the 16th. If it passes, they have a week without light, and the new flat is
at 0.20. The kitchen, the oven and the plants have no such day before the
move itself.

The kitchen is one room of four, so with only the kitchen packed, the goal
"our things are in boxes" goes from 0.30 to 0.60, and not to 1.

```console
$ prodrome init flat-3
$ cd flat-3
$ prodrome add carried --body "Somebody carries our things on the 26th" --priority 20 --at 2026-09-07
$ prodrome add packed --body "Our things are in boxes" --priority 30 --at 2026-09-07
$ prodrome add deposit --body "The landlord returns the deposit" --priority 55 --at 2026-09-07
$ prodrome add settled --body "The new flat is a home" --priority 40 --at 2026-09-07
$ prodrome add home --body "The move goes well" --all-of carried,packed,deposit,settled --at 2026-09-07
$ prodrome add van --body "Book the van" --deadline 2026-09-14 --at 2026-09-07
$ prodrome add oven --body "Clean the oven" --at 2026-09-07
$ prodrome add kitchen --body "Pack the kitchen" --at 2026-09-07
$ prodrome add power --body "Move the electricity contract" --deadline 2026-09-16 --at 2026-09-07
$ prodrome add plants --body "Find a home for the big plants" --at 2026-09-07
$ prodrome link van carried --done 0.95 --missed 0.1 --at 2026-09-07
$ prodrome link kitchen packed --done 0.6 --at 2026-09-07
$ prodrome link oven deposit --done 0.9 --at 2026-09-07
$ prodrome link power settled --done 0.8 --missed 0.2 --at 2026-09-07
$ prodrome link plants settled --done 0.45 --at 2026-09-07
$ prodrome list --at 2026-09-07
10 open at 2026-09-07T00:00:00 — standing behind every writer — priced against the root home
0.624  van      Book the van
0.967  kitchen  Pack the kitchen
0.989  power    Move the electricity contract
0.996  plants   Find a home for the big plants
0.997  oven     Clean the oven
0.200  carried  Somebody carries our things on the 26th
0.550  deposit  The landlord returns the deposit
0.266  home     The move goes well
0.300  packed   Our things are in boxes
0.400  settled  The new flat is a home
```

The van is first, and by a wide margin. She makes the check with each pair of
neighbours, and agrees each time. Then she books the van, and looks again.

```console
$ prodrome done van --at 2026-09-08
$ prodrome list --at 2026-09-08
9 open at 2026-09-08T00:00:00 — standing behind every writer — priced against the root home
0.775  kitchen  Pack the kitchen
0.914  power    Move the electricity contract
0.980  plants   Find a home for the big plants
0.987  oven     Clean the oven
1.000  carried  Somebody carries our things on the 26th
0.550  deposit  The landlord returns the deposit
0.389  home     The move goes well
0.300  packed   Our things are in boxes
0.400  settled  The new flat is a home
$ cd ..
```

The kitchen is next, and then the electricity. This is what she would tell a
friend who asked. The oven is last, which is what she would have told the
friend too, if she had not hated it so much.

Two things in this list need a word. The goals stand under the work, with
their level and not a price, as chapter 5 explains. And `carried` is at 0.95
now, but it stands among the todos with a price of 1.000. No open work is
left for it, so the list treats it as a thing that somebody could do
directly, and the price shows that doing it would add almost nothing.

## The second example: a school play

In October, Ada says yes to the school. The play is about a ship, and the
opening night is the 20th of November. She knows the questions now, and
writes the goals first. She finds three: the actors know the play, the stage
looks like a ship, and people come to see it.

```console
$ prodrome init ship
$ cd ship
$ prodrome add lines --body "The actors know the play" --priority 35 --at 2026-10-12
$ prodrome add stage --body "The stage looks like a ship" --priority 40 --at 2026-10-12
$ prodrome add seats --body "People come to see it" --priority 50 --at 2026-10-12
$ prodrome add play --body "The play goes well" --all-of lines,stage,seats --at 2026-10-12
$ prodrome add rehearse --body "Hold a full run-through" --deadline 2026-11-20 --at 2026-10-12
$ prodrome add lamps --body "Borrow the lamps from the town hall" --deadline 2026-11-20 --at 2026-10-12
$ prodrome add backdrop --body "Paint the backdrop" --deadline 2026-11-20 --at 2026-10-12
$ prodrome add posters --body "Hang the posters" --deadline 2026-11-20 --at 2026-10-12
$ prodrome add programmes --body "Print the programmes" --deadline 2026-11-20 --at 2026-10-12
$ prodrome link rehearse lines --done 0.9 --missed 0.1 --at 2026-10-12
$ prodrome link lamps stage --done 0.9 --missed 0.1 --at 2026-10-12
$ prodrome link backdrop stage --done 0.9 --missed 0.1 --at 2026-10-12
$ prodrome link posters seats --done 0.9 --missed 0.1 --at 2026-10-12
$ prodrome link programmes seats --done 0.6 --missed 0.1 --at 2026-10-12
$ prodrome list --at 2026-10-12
9 open at 2026-10-12T00:00:00 — standing behind every writer — priced against the root play
0.826  rehearse    Hold a full run-through
0.912  backdrop    Paint the backdrop
0.912  lamps       Borrow the lamps from the town hall
0.969  posters     Hang the posters
0.983  programmes  Print the programmes
0.350  lines       The actors know the play
0.396  play        The play goes well
0.500  seats       People come to see it
0.400  stage       The stage looks like a ship
```

The order looks sensible, and that is a danger: a list can be right for today
by luck. Ada has learned to look at a second day. The town hall lends its
lamps to somebody else from the 7th of November. What does the list show on
that day?

```console
$ prodrome list --at 2026-11-07
9 open at 2026-11-07T00:00:00 — standing behind every writer — priced against the root play
0.829  rehearse    Hold a full run-through
0.916  backdrop    Paint the backdrop
0.916  lamps       Borrow the lamps from the town hall
0.970  posters     Hang the posters
0.983  programmes  Print the programmes
0.350  lines       The actors know the play
0.396  play        The play goes well
0.500  seats       People come to see it
0.400  stage       The stage looks like a ship
```

It shows the same as today. The lamps are gone, and the list still tells her
to borrow them, with no more haste than before. She reads her answers again.

**Question 4 was answered with the date of the event.** Every deadline is the
opening night. But the last day on which a piece of work helps is almost never
the day of the event. The lamps can be borrowed until the 6th. A poster needs
a week on the wall, so the 13th. A run-through on the opening day teaches
nobody anything, so the 18th, and the same for the backdrop, because paint
must dry. The programmes can go to the printer until the 19th.

**The levels were copied and not judged.** Four links say 0.9, and all five
say 0.1. A row of equal numbers means that somebody stopped asking. With only the
lamps, the stage is a well-lit empty floor: 0.60. With only the backdrop, 0.65.
One run-through brings the actors to 0.70. A day that passes does not cost
the same everywhere either. Without the lamps, nobody in the back rows sees
the stage: 0.20. Without the backdrop, they see a bare wall, which is a little
worse than it looks today: 0.35. Without the programmes, nobody goes home: the
goal stays where it is.

## When two answers do not agree

Ada comes to the audience. She has a fact for this one, because the
school sells tickets: 30 of 120 seats are taken. So she writes 0.25 in place
of her first guess, 0.50. The posters brought 40 people last year, so with
the posters, 70 of 120 seats, or 0.60. The programmes bring almost nobody.

```console
$ prodrome revise rehearse --deadline 2026-11-18 --at 2026-10-12T10:00:00
$ prodrome revise lamps --deadline 2026-11-06 --at 2026-10-12T10:00:00
$ prodrome revise backdrop --deadline 2026-11-18 --at 2026-10-12T10:00:00
$ prodrome revise posters --deadline 2026-11-13 --at 2026-10-12T10:00:00
$ prodrome revise programmes --deadline 2026-11-19 --at 2026-10-12T10:00:00
$ prodrome revise seats --priority 25 --at 2026-10-12T10:00:00
$ prodrome link rehearse lines --done 0.7 --missed 0.2 --at 2026-10-12T10:00:00
$ prodrome link lamps stage --done 0.6 --missed 0.2 --at 2026-10-12T10:00:00
$ prodrome link backdrop stage --done 0.65 --missed 0.35 --at 2026-10-12T10:00:00
$ prodrome link posters seats --done 0.6 --missed 0.25 --at 2026-10-12T10:00:00
$ prodrome link programmes seats --done 0.27 --missed 0.25 --at 2026-10-12T10:00:00
$ prodrome list --at 2026-10-12T10:00:00
9 open at 2026-10-12T10:00:00 — standing behind every writer — priced against the root play
0.751  posters     Hang the posters
0.950  programmes  Print the programmes
0.954  rehearse    Hold a full run-through
0.973  lamps       Borrow the lamps from the town hall
0.976  backdrop    Paint the backdrop
0.350  lines       The actors know the play
0.302  play        The play goes well
0.250  seats       People come to see it
0.400  stage       The stage looks like a ship
```

Now the posters are first, and the programmes come before the run-through.
Ada makes the check: posters, or a run-through with the actors? She would be
sorrier to leave the run-through. The count leads to one order, and
the comparison to another. Which one does she believe?

Neither, at first. When two answers disagree, they often answer two different
questions, so she writes down in words what each one means:

- The count means: "a quarter of the seats are taken".
- The comparison means: "I would rather have good actors before 30 people than
  a full hall that watches them forget the second act".

Both are true. The mistake is between them. "A quarter of the seats" is a
fact, and 0.25 is a level on the scale where 0 is "the play failed for me".
Ada used the fact as if it were the level. A play before 30 parents has not
failed. She asks where it stands beside the actors, who are at 0.35: somewhat
better than that. So the audience is at 0.40.

She does not throw the count away. It is still the best source for what
the posters *change*: from a quarter of the hall to more than half. She keeps
0.60 for that. If the last day for the posters passes, the seats stay about
where they are, or a little lower: 0.35.

```console
$ prodrome revise seats --priority 40 --at 2026-10-12T11:00:00
$ prodrome link posters seats --done 0.6 --missed 0.35 --at 2026-10-12T11:00:00
$ prodrome link programmes seats --done 0.42 --missed 0.40 --at 2026-10-12T11:00:00
$ prodrome list --at 2026-10-12T11:00:00
9 open at 2026-10-12T11:00:00 — standing behind every writer — priced against the root play
0.870  rehearse    Hold a full run-through
0.933  lamps       Borrow the lamps from the town hall
0.937  backdrop    Paint the backdrop
0.942  posters     Hang the posters
0.988  programmes  Print the programmes
0.350  lines       The actors know the play
0.379  play        The play goes well
0.400  seats       People come to see it
0.400  stage       The stage looks like a ship
```

And on the 5th of November, one day before the last day for the lamps, if
nothing is done until then:

```console
$ prodrome list --at 2026-11-05
9 open at 2026-11-05T00:00:00 — standing behind every writer — priced against the root play
0.774  lamps       Borrow the lamps from the town hall
0.913  rehearse    Hold a full run-through
0.966  posters     Hang the posters
0.969  backdrop    Paint the backdrop
0.993  programmes  Print the programmes
0.350  lines       The actors know the play
0.379  play        The play goes well
0.400  seats       People come to see it
0.400  stage       The stage looks like a ship
```

The lamps are first on the day when that is true. Nobody had to remember it.
The curve of `stage` shows why. It is the level of the goal on each day, if
nobody does anything. The step down is the last day for the lamps. The last day
for the backdrop makes no second step, because a dark stage at 0.20 is already
worse than a bare wall at 0.35.

<!-- curve: stage from 2026-10-12 to 2026-11-24 -->
![The level of the stage is 0.40 until 6 November, falls to 0.20 when the last day for the lamps passes, and stays there.](curves/stage.svg)

```console
$ cd ..
```

This is what Ada did, in a form that you can use:

1. **Say each answer in a full sentence.** Two answers that seem to
   contradict each other are often about two different things.
2. **Look for something that you can count or look up**: seats, days, money, a
   date in a contract. A memory of a similar case is also good, such as last
   year's posters. A fact is better than a feeling about how it will go,
   because people picture their plans without the delays.
3. **Turn the fact into a level by comparison.** Put two goals side by side
   and ask which state you would rather live with. People are bad at "how good
   is this, from 0 to 1?" and much better at "which of these two is worse?".
   So use the comparison to place the goals against each other, and use the
   fact to say how far the work moves one of them.
4. **If you still cannot decide, stop.** Try both numbers. If the first two
   lines of the list stay the same, the difference does not matter today. If
   they change, you have found the one thing that is worth a phone call.

Do not look for a more exact number than you have. Nobody can tell 0.40 from
0.42 by thinking. Steps of 0.05 are enough for almost everything, and the
order rarely depends on less.

## The wrong tries, on one page

| What Ada saw | The question with the wrong answer | What she had done |
|---|---|---|
| The most hated chore is first. | 1 | She rated the work and not a goal. |
| A small matter is before a large one. | 1 | Two goals had two different scales. |
| After one thing is done, its partner no longer matters. | 3 | She pictured the end, with all the other work done too. |
| The list on a later day says nothing about a day that passed. | 4 | She used the date of the event. |
| Several numbers are the same. | 3 and 4 | She copied, and did not ask. |
| A count and a comparison disagree. | 2 | She used a fact as a level. |

## Do it with your own work

Go to the store that you made in chapter 1, and choose something with an end
that you can see, such as a trip, a party or a repair. Take a sheet of paper
before you type.

1. Write two to four goals. For each one, write a sentence for 0 and a
   sentence for 1. If you cannot write the sentence for 0, it is probably work
   and not a goal.
2. Put the goals in order, the worst first, only by comparing them in pairs.
   Then write a number beside each. The numbers must keep the order.
3. Write five pieces of work. For each one, say this sentence aloud: "If only
   this is done, and nothing else, then ... is at ...".
4. For each one, find the last day on which it helps. If you wrote the date of
   the event, ask what has to happen between the work and the event.
5. Type it in, as Ada did in the third try, into your own store. Put the new
   goals under one group, for example `trip`, and put that group under the one
   from chapter 3 with `prodrome revise life --all-of trip`. A store with two
   groups at the top has no prices, because the program does not know which of
   the two to serve. Then read the list for today and for one day a week
   before the end.
6. Make the check with the first two lines. If you disagree with the list,
   use the table above to find the question, and correct its answer.

You are done when you can say, for each number, why it is not 0.2 higher and
not 0.2 lower.
