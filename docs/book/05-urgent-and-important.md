# 5. Urgent and important

It is Monday, the 2nd of March. The electricity bill is due tomorrow. Ada has a
coupon for the bakery that ends on Wednesday. And there is Chidi, a friend from
an earlier job. They have not talked for a year.

Nobody has to tell Ada to pay the bill. And nobody will ever tell her to write
to Chidi. There is no day on which it is too late. There is only, every day,
something else that has to be done first. This is how a year went by.

Two different questions are hidden in the word "first":

- How soon does something get worse if I wait? A thing is *urgent* if the
  answer is "tomorrow".
- How much is lost if I never do it? A thing is *important* if the answer is "a
  lot".

The coupon is urgent and not important. Chidi is important and not urgent. The
bill is both, today. People tend to mix the two up, because an urgent thing
makes itself heard and an important one does not. So the list must not mix them
up.

## Write down both

A shape holds both answers. How soon it falls says how urgent the thing is. How
low it falls says how much is lost. Ada wrote all of this a month ago, on the
2nd of February:

```console
$ prodrome init march
$ cd march
$ prodrome add bill --body "Pay the electricity bill" \
    --deadline 2026-03-03 --lead-up-days 5 --start 60 --end 5 --at 2026-02-02
$ prodrome add coupon --body "Use the coupon for the bakery" \
    --deadline 2026-03-04 --lead-up-days 3 --start 90 --end 85 --at 2026-02-02
$ prodrome add chidi --body "Write to Chidi" --at 2026-02-02 \
    --term "Curve(points=(CurvePoint(at=datetime(2026, 2, 2), value=0.35), CurvePoint(at=datetime(2026, 12, 31), value=0.15)))"
$ prodrome add shelf --body "Put up the shelf" --priority 70 --at 2026-02-02
$ prodrome add home --body "My life goes well" --all-of bill,coupon,chidi,shelf --at 2026-02-02
```

Look at the `--end` of the coupon. If Ada misses it, she pays the full price
for some rolls. That is 0.85, nearly nothing. It is tempting to write a low
number there, because Wednesday is so close. But how close Wednesday is stands
in `--deadline` already. The end level answers only the second question.

## What the price says

The four things are in one group, so the list shows prices. This is the Monday:

```console
$ prodrome list --at 2026-03-02
5 open at 2026-03-02T00:00:00 — standing behind every writer — priced against the root home
0.289  bill    Pay the electricity bill
0.980  chidi   Write to Chidi
0.999  shelf   Put up the shelf
1.000  coupon  Use the coupon for the bakery
0.316  home    My life goes well
```

The number of a todo compares two futures of the whole group. In one, nobody
does anything. In the other, this one thing is done today, and nothing else is.
The price is the worth of the first future divided by the worth of the second.

So the bill at 0.289 says: if Ada leaves the bill, she has less than a third of
what she has if she pays it. The coupon at 1.000 says: with or without it, the
future is the same as far as anybody can see.

How far does the program look? It looks at the group now, and in 1, 2, 4, 8, 16
and 32 days. The near days count more than the far ones, because Ada knows more
about them, and because a good thing that comes sooner lasts longer. This is
why a price sees a deadline before it comes. The bill is not late today, but
tomorrow evening is in the price already.

Now look at Chidi: 0.980. That is nearly nothing. Does the list say that a
friend does not matter? No. It says that a letter to Chidi *today, with the
bill unpaid*, changes little. While one member is about to fall to 0.05, the
whole goes down with it, letter or no letter. You know this from chapter 3: the
worst member decides.

## Read the list for three days

One list cannot show what is urgent and what is important. Three lists can. Ada
asks for a day two weeks ago:

```console
$ prodrome list --at 2026-02-16
5 open at 2026-02-16T00:00:00 — standing behind every writer — priced against the root home
0.559  chidi   Write to Chidi
0.893  bill    Pay the electricity bill
0.990  shelf   Put up the shelf
1.000  coupon  Use the coupon for the bakery
0.473  home    My life goes well
```

Two weeks before the last day, Chidi is first. The bill is at 0.893, because
its last day is two weeks away, and only the days that count little come after
it. On Monday the two have changed places. Then Ada pays the bill, which takes
five minutes, and asks for Tuesday:

```console
$ prodrome done bill --at 2026-03-02T10:00:00
$ prodrome list --at 2026-03-03
4 open at 2026-03-03T00:00:00 — standing behind every writer — priced against the root home
0.544  chidi   Write to Chidi
0.991  shelf   Put up the shelf
0.998  coupon  Use the coupon for the bakery
0.461  home    My life goes well
```

Here are the three days next to each other:

| | 16 February | 2 March | 3 March |
|---|---|---|---|
| bill | 0.893 | 0.289 | paid |
| Chidi | 0.559 | 0.980 | 0.544 |
| coupon | 1.000 | 1.000 | 0.998 |
| shelf | 0.990 | 0.999 | 0.991 |

Read along the lines. The bill was high, then very low, then gone. This is what
an urgent thing looks like: its price depends on the day. Chidi is low on each
day on which nothing burns. This is what an important thing looks like. And the
coupon never gets low, not even one day before it ends. It is urgent, and the
list shows that this alone is no reason to do it.

So there is a simple habit. When the first line of your list is an urgent
thing, do it, and then look at the list again. If you stop after the urgent
thing, you are where Ada was for a year.

## When the last day is over

What if Ada had forgotten the bill? In a copy of her store, she does not pay
it:

```console
$ cd ..
$ prodrome init forgotten
$ cd forgotten
$ prodrome add bill --body "Pay the electricity bill" \
    --deadline 2026-03-03 --lead-up-days 5 --start 60 --end 5 --at 2026-02-02
$ prodrome add shelf --body "Put up the shelf" --priority 70 --at 2026-02-02
$ prodrome add home --body "My life goes well" --all-of bill,shelf --at 2026-02-02
$ prodrome list --at 2026-03-10
3 open at 2026-03-10T00:00:00 — standing behind every writer — priced against the root home
1.000  shelf  Put up the shelf
1.000  bill   Pay the electricity bill
0.059  home   My life goes well
```

The bill has the price 1.000. That looks wrong, and it is worth a minute. Ada
said that the 3rd of March is the last day. The program believes her. After the
last day, paying changes nothing, so it is not a reason to pay. The group stays
at 0.059, because the damage is done.

The price is right for what Ada wrote. But the world has moved on. There is a
reminder in her letter box: pay by the 17th, with a small fee. So there is a
new last day, and she has to say so:

```console
$ prodrome revise bill \
    --deadline 2026-03-17 --lead-up-days 7 --start 50 --end 5 --at 2026-03-10
$ prodrome list --at 2026-03-10
3 open at 2026-03-10T00:00:00 — standing behind every writer — priced against the root home
0.503  bill   Pay the electricity bill
0.915  shelf  Put up the shelf
0.786  home   My life goes well
$ cd ..
```

Now the bill is first again. A group that is very low, over a list in which
everything has the price 1.000, is a sign. Look for a last day that is over,
and say how things are today.

## Goals in the list

When you link a piece of work to a goal, as in chapter 2, the list prices the
work, and not the goal. The goal then stands below the work. Its number is its
level and not a price, because a goal is nothing that you can do. The last
lines of a list tell you how things are. The first lines tell you what to do
about it.

## Do it with your own things

Ask your own list for three days: today, in a week, and in a month.

```console
$ cd mine
$ prodrome list
$ prodrome list --at 2027-01-15
$ prodrome list --at 2027-02-15
$ cd ..
```

(Write your own days in place of these.) The lists of the later days show what
happens if you do nothing until then. Look for two things:

- Something that is low on one day and high on another. This is urgent. Is its
  last day right? And is its end level about what you lose, and not about how
  near the day is?
- Something that is near the top on every day. This is important, and you may
  not have noticed, since it was never first. Find the smallest piece of it
  that you can do this week, and link it with `prodrome link`.
