# 1. A number for how well something is

Ada has a balcony. There are tomatoes on it, a wooden bench, and a string of
lights that she put up last summer. It is Monday the 8th of June, and she has
half an hour. Which of the three should she look at?

She could write a list of jobs: water, paint, untangle. But a list of jobs does
not say which one matters today. For that, she has to look at the things
themselves. So she asks of each one: how well is it?

The tomatoes are fine. They want water, but the leaves are green. The paint of
the bench is coming off, and the wood under it is getting wet. The lights hang
a little crooked, and they work.

## From 0 to 1

Ada writes each answer as one number from 0 to 1.

- **1** means: I want nothing more here. If it stays like this, I am content.
- **0** means: nothing that I want from this is left. The tomatoes are dead, or
  the bench is broken.
- **0.5** is the middle: it is as far from good as it is from lost.

This number is the *level* of the thing. The program takes it in hundredths, so
80 is the level 0.80. In the commands below, `init` makes a new directory for a
list, and `add` puts one thing in it. The first word after `add` is a short
name, so that Ada can speak of the thing again. The option `--body` holds the
words that she wants to read, and `--priority` holds the level.

```console
$ prodrome init balcony
$ cd balcony
$ prodrome add tomatoes --body "The tomatoes grow" --priority 80 --at 2026-06-08
$ prodrome add bench --body "The bench is good to sit on" --priority 35 --at 2026-06-08
$ prodrome add lights --body "The lights look nice" --priority 90 --at 2026-06-08
$ prodrome list --at 2026-06-08
3 open at 2026-06-08T00:00:00 — standing behind every writer
0.350  bench     The bench is good to sit on
0.800  tomatoes  The tomatoes grow
0.900  lights    The lights look nice
```

Read the list from the top. The lowest level comes first, because that is where
the most is missing. Ada takes the sandpaper and goes to the bench.

The first line says how many things are open, and for which moment the list is.
The words "standing behind every writer" mean that the list believes everybody
who wrote in it. That is only Ada. Chapter 8 has two writers.

Each thing in the list is called a *todo*, also when it is a state, such as
"the tomatoes grow", and not a job. A todo has one level at each moment.

## It is not a number for importance

The option is called `--priority`, and that word invites a mistake. Ada's
neighbour Ben makes it on the same evening. He loves his tomatoes more than
anything else on his balcony, so he gives them 95. He does not care about his
bench, so he gives it 10. His list tells him to go and paint the bench.

Ben answered "how important is this to me?". The list asks "how well is it?".
The two questions often have opposite answers, because people look after the
things that they love. Ben's tomatoes are doing well *because* they matter to
him, and so they need nothing today.

If you are not sure which question you answered, put your number in this
sentence, and say it aloud: "If this stays exactly as it is, that is ... out of
1 for me." Ben would not say that a bench with fresh paint is 0.10.

How much a thing matters beside other things is also a real question. The
answer to it is not a second number on the same thing. It comes from what the
thing is for, and chapters 2 and 3 are about that.

## It belongs to a day

A level says how well something is *now*. On Tuesday, Ada leaves for four days.
It is hot, and nobody waters the tomatoes. On Saturday she comes back and looks
at the list before she looks at the balcony:

```console
$ prodrome list --at 2026-06-13
3 open at 2026-06-13T00:00:00 — standing behind every writer
0.350  bench     The bench is good to sit on
0.800  tomatoes  The tomatoes grow
0.900  lights    The lights look nice
```

The list says 0.800 for the tomatoes. The tomatoes say something else: half the
leaves are brown. The program did not make an error. On Monday, Ada wrote one
number and nothing about what happens later. So the list holds the last thing
that it was told. She tells it what she sees now. The command `revise` gives a
todo a new level from that moment on:

```console
$ prodrome revise tomatoes --priority 30 --at 2026-06-13
$ prodrome list --at 2026-06-13
3 open at 2026-06-13T00:00:00 — standing behind every writer
0.300  tomatoes  The tomatoes grow
0.350  bench     The bench is good to sit on
0.900  lights    The lights look nice
```

The tomatoes are first. And what about Monday? They *were* fine on Monday, and
that is still true. The list for Monday has not changed:

```console
$ prodrome list --at 2026-06-08
3 open at 2026-06-08T00:00:00 — standing behind every writer
0.350  bench     The bench is good to sit on
0.800  tomatoes  The tomatoes grow
0.900  lights    The lights look nice
```

So the tomatoes do not have one level for good. They have a level at each
moment, and you can draw it:

<!-- curve: tomatoes from 2026-06-08 to 2026-06-20 -->
![The level of the tomatoes is 0.80 from 8 June to 13 June, and 0.30 after that.](curves/tomatoes.svg)

The line is flat, and then it falls in one step. The leaves did not turn brown
in one step on Saturday. They dried a little each day, while Ada was away and
wrote nothing. She knew on Monday that this would happen. Everybody knows it
who has had tomatoes. If she had written down that they go from 0.80 to 0.30 in
five hot days, then the list would have put them first before she came home,
and not after.

That is why a level changes with time even when nobody touches the thing: the
world goes on. Milk turns, a date comes closer, a friend waits for an answer.
Chapter 4 shows how to write such a shape once, so that the list knows it from
then on.

```console
$ cd ..
```

## Do it with your own things

Make a store of your own. A *store* is the directory in which the program keeps
what you write. You will use this one in every chapter. Go to the directory
that you made for the book, and type:

```console
$ prodrome init mine
$ cd mine
```

Now choose three things in your life that can be well or badly. Take states,
and not jobs: "my bicycle takes me to work", and not "repair the bicycle". For
each one:

1. Write one sentence for 0 and one for 1, on paper.
2. Say where it is today between the two.
3. Add it. This is how it looks for the bicycle. You do not need `--at`,
   because it is about your own day:

```console
$ prodrome add bicycle --body "My bicycle takes me to work" --priority 60
```

Then read your list:

```console
$ prodrome list
$ cd ..
```

Look at the first line under the heading. Is that the thing where the most is
missing? If not, read your number for it aloud in the sentence above, and
correct it with `revise`. You are done when you can say each of your three
numbers in that sentence and mean it.
