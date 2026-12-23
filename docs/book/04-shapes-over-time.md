# 4. Shapes over time

In April, Ada gets a garden. It is the 6th, a Monday. In chapter 1 she wrote
one number for her tomatoes, and the number was wrong five days later. A garden
has far more of this. Some things in it have a last day, some get worse a
little each day, some have to be done again and again. She does not want to
write a new number for each of them every morning.

She does not have to. Most things change in a way that she knows beforehand.
She can write down the whole way at once, as a *shape*: a level for each
moment, also for the moments that have not come yet. This chapter has five
shapes. Under each command is the curve that the program draws from it. Do not
study the command at first. Look at the curve, and then at the numbers.

```console
$ prodrome init garden
$ cd garden
```

## A last day

The beans must be in the ground by the 15th of May, or there are no beans this
year. Digging the bed and sowing take a few evenings.

```console
$ prodrome add beans --body "The beans are in the ground" \
    --deadline 2026-05-15 --lead-up-days 7 --start 60 --end 5 --at 2026-04-06
```

<!-- curve: beans from 2026-04-06 to 2026-05-25 -->
![The level is 0.98 until 8 May, drops to 0.60, falls to 0.05 on 15 May, and stays there.](curves/beans.svg)

Read the curve from the left. Through April the beans are not sown, and that is
no problem, so the level is near 1. It is 0.98 and not 1, because something is
still open. One week before the last day, the level drops to 0.60. This is the
moment to begin. Then it falls each day, because each day leaves less room for
rain or a sore back. On the last day it is 0.05, and there it stays: no beans.
A last day also says that the work is of no use afterwards. Beans that are sown
in June do not repair the summer.

The command has four numbers, and each one answers a question:

- `--deadline`: what is the last day? The program takes 17:00 on that day.
- `--lead-up-days`: how many days before that must you begin? This is the time
  that the work takes, with some room for bad luck. If you leave it out, it is
  3.
- `--start`: how well is it when the time to begin has come, and you have not
  begun? If you leave it out, it is 55.
- `--end`: how well is it when the last day is over? If you leave it out, it is
  5.

Why not write a low number today, so that she cannot forget the beans? Because
then the beans stand at the top for a month in which nobody can sow them. Ada
would learn to skip the first line of her list, and then the list is worth
nothing.

## A slow decay

The soil is good now. Every plant takes something out of it, and without
compost it will be poor in autumn. There is no last day. It gets worse, a
little at a time.

No option of `add` has this shape. The option `--term` takes any shape, written
out in full. The full form of a shape is called a *term*:

```console
$ prodrome add soil --body "The soil is rich" --at 2026-04-06 \
    --term "Curve(points=(CurvePoint(at=datetime(2026, 4, 6), value=0.9), CurvePoint(at=datetime(2026, 10, 31), value=0.4)))"
```

<!-- curve: soil from 2026-04-06 to 2026-11-30 -->
![The level falls in a straight line from 0.90 in April to 0.40 at the end of October, and stays there.](curves/soil.svg)

The command is long, but you can read it piece by piece. A `Curve` is a line
through points. Each `CurvePoint` has a day and the level on that day. Before
the first point and after the last one, the line is flat. You can give more
than two points, so a `Curve` can be any line that you can draw by hand.

The numbers come from one question: how will it be on some later day if I do
nothing? That is often easier than to say how fast it gets worse. Pick a day,
picture the thing on that day, and write its level.

Why not a deadline with a very long time to begin? The picture would look the
same. But the 31st of October is not a last day. Compost helps in November too,
and Ada would tell the program that it does not.

## A chore that repeats

The seedlings on the windowsill need water. Just after watering they are fine,
0.90. Four dry days later they are dead, 0.05, and water does not help any
more. So this is a last day again, and a new one after each watering. Ada
writes the fall when she waters. When she waters again, she writes it again,
from that day:

```console
$ prodrome add seedlings --body "The seedlings have water" \
    --deadline 2026-04-10 --lead-up-days 4 --start 90 --end 5 --at 2026-04-06T17:00:00
$ prodrome revise seedlings \
    --deadline 2026-04-13 --lead-up-days 4 --start 90 --end 5 --at 2026-04-09T17:00:00
$ prodrome revise seedlings \
    --deadline 2026-04-15 --lead-up-days 4 --start 90 --end 5 --at 2026-04-11T17:00:00
```

<!-- curve: seedlings from 2026-04-06 to 2026-04-18 -->
![The level falls from 0.90, jumps back to 0.90 on 9 April and on 11 April, and then falls to 0.05 on 15 April.](curves/seedlings.svg)

Each tooth is one fall of four days that somebody interrupts. She does not use
`done`. A chore like this is never finished. What ends is one round of it. The
last tooth shows what the list expects if she forgets: on the 15th the
seedlings are dead, and long before that they are first in the list.

Notice that the teeth have different lengths. Ada watered after three days, and
then after two. The fall starts when the work was really done, and not on a
fixed day of the week.

Some chores do follow the calendar. The town collects garden waste every second
Tuesday. If Ada misses it, she cannot repair that on Wednesday. She has to wait
for the next one, and so the curve must not wait for her either.

This shape is a term too:

```console
$ prodrome add waste --body "The garden waste is at the street" --at 2026-04-06 \
    --term "Periodic(period=timedelta(days=14), anchor=datetime(2026, 4, 7, 7), term=Decay(start=0.5, end=0.2, end_date=datetime(2026, 4, 21, 7), lead_up=timedelta(days=2)))"
```

<!-- curve: waste from 2026-04-06 to 2026-05-10 -->
![Every fourteen days, the level is 0.98, drops to 0.50 two days before the collection, and falls to 0.20.](curves/waste.svg)

`Periodic` repeats a shape every 14 days, counted from the 7th of April at
7:00. The shape that it repeats is a `Decay`. That is the fall that you know
from the beans, with the same four numbers: from 0.50 to 0.20, in the two days
before the 21st at 7:00.

## A wait for somebody else

Ben has promised seed potatoes. Ada cannot plant them before he brings them.
There are two things here, and they have two shapes.

The first is Ben's promise. Ada does not want to think about it for two weeks.
If the potatoes are not there by then, she wants to call him.

The second is her own work. It cannot begin yet. But when the potatoes lie in
her shed, they begin to go soft, and two weeks later they are of no use. Ada
does not know the day on which this fall begins. She knows what it waits for.

```console
$ prodrome add promise --body "Ben brings the seed potatoes" \
    --deadline 2026-05-04 --lead-up-days 14 --start 50 --end 20 --at 2026-04-06
$ prodrome add potatoes --body "The potatoes are in the ground" --at 2026-04-06 \
    --term "After(event='promise', anchor=datetime(2026, 4, 6), term=Decay(start=0.8, end=0.1, end_date=datetime(2026, 4, 20), lead_up=timedelta(days=14)), pending=Flat(0.98))"
```

In `After`, the word `event` names the todo that this one waits for. `pending`
is the level until then. `term` is the shape that begins when that todo is
done. The program moves the shape: Ada writes it as if the wait ended on the
day `anchor`, and if it ends 18 days later, the shape begins 18 days later.

Ada calls Ben on the 21st, and he comes on the 24th:

```console
$ prodrome done promise --at 2026-04-24
```

This is the promise:

<!-- curve: promise from 2026-04-06 to 2026-05-06 -->
![The level is 0.98 until 20 April, drops to 0.50, rises to 1 when Ben brings the potatoes on 24 April.](curves/promise.svg)

And this is her own work, which waited for it:

<!-- curve: potatoes from 2026-04-06 to 2026-05-16 -->
![The level is 0.98 until Ben brings the potatoes on 24 April. Then it falls from 0.80 to 0.10 in two weeks.](curves/potatoes.svg)

There is also a shorter form. If a piece of work is only as urgent as the thing
that it waits for, `--as` says so. Ada wants to lend Ben her sieve when he
brings the potatoes, and there is nothing more to say about it:

```console
$ prodrome add sieve --body "Lend Ben the sieve" --as promise --at 2026-04-06
$ prodrome list --at 2026-04-22
7 open at 2026-04-22T00:00:00 — standing behind every writer
0.050  seedlings  The seedlings have water
0.472  promise    Ben brings the seed potatoes
0.472  sieve      Lend Ben the sieve
0.862  soil       The soil is rich
0.980  beans      The beans are in the ground
0.980  potatoes   The potatoes are in the ground
0.980  waste      The garden waste is at the street
```

The sieve has the level of the promise on every day, also when Ada changes the
promise later.

## Good only for a while

At the end of May, the elder bush flowers for two weeks. Ada wants to make
syrup. Before that, there is nothing to pick. After it, there is nothing to
pick either.

```console
$ prodrome add syrup --body "Make syrup from the elder flowers" --at 2026-04-06 \
    --term "Piecewise(head=Flat(0.98), pieces=(Piece(at=datetime(2026, 5, 25), term=Decay(start=0.6, end=0.2, end_date=datetime(2026, 6, 8), lead_up=timedelta(days=14))), Piece(at=datetime(2026, 6, 8), term=Absent()),))"
```

<!-- curve: syrup from 2026-05-11 to 2026-06-22 -->
![The level is 0.98 until 25 May, falls from 0.60 to 0.20 until 8 June, and then the line ends.](curves/syrup.svg)

The line ends. That is not a mistake in the picture. After the 8th of June, the
todo has no level, and the list writes `∅` and puts it at the bottom. The beans
stay at 0.05 when their day is over, because Ada still has to do something
about it: she needs another plan for the summer. Nobody has to do anything
about flowers that are gone.

`Piecewise` puts shapes one after the other. `head` is the first one. Each
`Piece` begins `at` a moment and lasts until the next one. `Absent()` is the
shape with no level.

When the flowers are gone, Ada closes the todo with `prodrome cancel syrup`. A
todo that nobody can do any more has no place in the list.

## One list from five shapes

Ada wrote each of these things once. Now she can ask for any day. This is a
Tuesday in the middle of May:

```console
$ prodrome list --at 2026-05-12
7 open at 2026-05-12T00:00:00 — standing behind every writer
0.050  seedlings  The seedlings have water
0.100  potatoes   The potatoes are in the ground
0.341  beans      The beans are in the ground
0.813  soil       The soil is rich
0.980  syrup      Make syrup from the elder flowers
0.980  waste      The garden waste is at the street
1.000  sieve      Lend Ben the sieve
$ cd ..
```

She finds the potatoes and the seedlings at their worst. In this story, she did
nothing after the 24th of April. She did not have to remember any of it, and
nobody had to look at the calendar.

## Which shape is it?

Ask these questions, in this order, and stop at the first yes:

1. Can it not begin until somebody else does something? Then it is a wait.
2. Does it come back after it is done? Then it is a chore. Does the fall begin
   when you do it, or on a fixed day?
3. Is there a day after which nothing can be done, and nothing needs to be
   done? Then it is good only for a while.
4. Is there a day after which it is too late, and that is a problem? Then it
   has a last day.
5. Does it get worse if you leave it alone? Then it is a slow decay.

If every answer is no, then one flat number is right, and `--priority` is all
that you need.

## Do it with your own things

Go through the things in your own store with these five questions. At least one
of them does not have a flat line. Before you type, draw its curve on paper:
time to the right, the level upward. Then find the numbers in your drawing.

The bicycle of chapter 1 gets worse through the winter. If nobody cleans it, it
is at 0.30 at the end of March. (If you read this in a later year, write the
days of the coming winter.)

```console
$ cd mine
$ prodrome revise bicycle \
    --term "Curve(points=(CurvePoint(at=datetime(2026, 12, 1), value=0.6), CurvePoint(at=datetime(2027, 3, 31), value=0.3)))"
$ prodrome show bicycle --at 2027-03-31
$ cd ..
```

The command `show` asks here for a day in the future. Under `price` it shows
the level of the bicycle on that day. Is this the level that you drew?
