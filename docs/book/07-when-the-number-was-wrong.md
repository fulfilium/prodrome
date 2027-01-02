# 7. When the number was wrong

A choir gives a concert at the end of April, and Ada sings in it. On the 2nd of
March she writes down how things are. The choir does not know the songs well,
the hall is hard to find, and nobody knows who pays for it. For each of the
three, she thinks of one piece of work:

```console
$ prodrome init choir
$ cd choir
$ prodrome add songs --body "The choir knows the songs" --priority 40 --at 2026-03-02
$ prodrome add hall --body "People find the hall" --priority 60 --at 2026-03-02
$ prodrome add money --body "The concert pays for itself" --priority 45 --at 2026-03-02
$ prodrome add concert --body "The concert goes well" --all-of songs,hall,money --at 2026-03-02
$ prodrome add evening --body "Add one evening of practice" --at 2026-03-02
$ prodrome add cakes --body "Sell cakes in the break" --at 2026-03-02
$ prodrome add signs --body "Put signs at the station" --at 2026-03-02
$ prodrome link evening songs --done 0.7 --at 2026-03-02
$ prodrome link cakes money --done 0.8 --at 2026-03-02
$ prodrome link signs hall --done 0.8 --at 2026-03-02
$ prodrome list --at 2026-03-03
7 open at 2026-03-03T00:00:00 — standing behind every writer — priced against the root concert
0.845  evening  Add one evening of practice
0.912  cakes    Sell cakes in the break
0.981  signs    Put signs at the station
0.453  concert  The concert goes well
0.600  hall     People find the hall
0.450  money    The concert pays for itself
0.400  songs    The choir knows the songs
```

The extra evening comes first, and the choir has it on the 20th. Ada marks it
as done. At the start of April, she looks at her list:

```console
$ prodrome done evening --at 2026-03-20
$ prodrome list --at 2026-04-02
6 open at 2026-04-02T00:00:00 — standing behind every writer — priced against the root concert
0.793  cakes    Sell cakes in the break
0.961  signs    Put signs at the station
0.977  songs    The choir knows the songs
0.536  concert  The concert goes well
0.600  hall     People find the hall
0.450  money    The concert pays for itself
```

The songs do not need her any more, says the list. They are at 0.70, and the
cakes are first. That evening she goes to the practice. In four of the nine
songs, half of the choir looks at the floor.

## The list repeats what you told it

Nobody measured 0.70. On the 2nd of March, Ada said: "with one more evening,
the songs are at 0.70". Then the evening took place, and the program did as she
had told it. The level of a goal after a piece of work is a promise that you
made before you did the work. It stays a promise until somebody looks.

So she looks, and says what is true now: 0.45. This is the same command as for
any other change. The option `--note` keeps the reason beside the number:

```console
$ prodrome revise songs --priority 45 --at 2026-04-02T21:00:00 \
    --note "At the practice, half of the choir did not know four of the nine songs"
$ prodrome list --at 2026-04-02T21:00:00
6 open at 2026-04-02T21:00:00 — standing behind every writer — priced against the root concert
0.875  songs    The choir knows the songs
0.884  cakes    Sell cakes in the break
0.976  signs    Put signs at the station
0.480  concert  The concert goes well
0.600  hall     People find the hall
0.450  money    The concert pays for itself
```

The songs are first again. They stand among the work and have a price, because
no open work is left for them. That is a message too: Ada needs a new idea
here.

<!-- curve: songs from 2026-03-02 to 2026-04-20 -->
![The level of the songs is 0.40, jumps to 0.70 on 20 March when the evening is done, and falls to 0.45 on 2 April when Ada corrects it.](curves/songs.svg)

She did not have to take the evening back. It took place. When a person gives a
goal a new level, that level counts all the work that was finished before it.
The 0.45 is what is true with the evening, so the program does not add the
evening on top a second time.

## The old list stays

Now Ada asks for the list of that morning once more:

```console
$ prodrome list --at 2026-04-02
6 open at 2026-04-02T00:00:00 — standing behind every writer — priced against the root concert
0.793  cakes    Sell cakes in the break
0.961  signs    Put signs at the station
0.977  songs    The choir knows the songs
0.536  concert  The concert goes well
0.600  hall     People find the hall
0.450  money    The concert pays for itself
```

It is what it was. The correction holds from nine o'clock in the evening, and
changes nothing before it. The jump on the 20th of March stays in the curve,
although we know now that it was wrong.

Why keep a wrong number? For two reasons.

The first is fairness. Somebody may ask Ada why she baked cakes on the 2nd of
April while the choir did not know the songs. The old list has the answer: on
that morning, this was the best that she knew. If the correction changed the
past, the list would show a person who saw the problem and baked cakes.

The second is that she can learn from it. Once we know how a thing ended, we
soon believe that we knew it all along. A month from now, Ada would say that
she never expected much from that evening. The list shows that she expected a
jump from 0.40 to 0.70, which is half of all that was missing, and that she got
from 0.40 to 0.45. That is a fact about how Ada judges, and she can use it
today.

The next piece of work is a second evening, for the four songs alone. At first
she wants to write 0.85, because this evening will be so much better planned.
But the last one was planned well too. What did it do? It moved the songs by
0.05. With only four songs to practise, it may do three times as much:

```console
$ prodrome add four --body "Practise the four hard songs" --at 2026-04-02T22:00:00
$ prodrome link four songs --done 0.6 --at 2026-04-02T22:00:00
$ prodrome list --at 2026-04-02T22:00:00
7 open at 2026-04-02T22:00:00 — standing behind every writer — priced against the root concert
0.884  cakes    Sell cakes in the break
0.916  four     Practise the four hard songs
0.976  signs    Put signs at the station
0.480  concert  The concert goes well
0.600  hall     People find the hall
0.450  money    The concert pays for itself
0.450  songs    The choir knows the songs
```

The cakes are first now, and the four songs come right after them. Would it
have been the same with 0.85? A store is a directory of files, so Ada
tries it in a copy:

```console
$ cp -r . ../choir-if
$ prodrome link four songs --store ../choir-if --done 0.85 --at 2026-04-02T22:00:00
$ prodrome list --store ../choir-if --at 2026-04-02T22:00:00
7 open at 2026-04-02T22:00:00 — standing behind every writer — priced against the root concert
0.881  four     Practise the four hard songs
0.884  cakes    Sell cakes in the break
0.976  signs    Put signs at the station
0.480  concert  The concert goes well
0.600  hall     People find the hall
0.450  money    The concert pays for itself
0.450  songs    The choir knows the songs
$ cd ..
```

Her hope would have put the evening first. This is what a promise that is too
large does: it moves the work in front of other work that would do more.

The best source for what a piece of work will do is what the last one of its
kind did. It is a better source than the plan, because a plan does not contain
the things that go wrong.

## Was it wrong, or did it change?

Two different things can make a number false. The world may have moved: the
hall was easy to find until the station closed. Or the number was wrong from
the first day, as with the evening. For the program there is no difference. In
both cases, you say what is true from now on, with `revise`.

For you there is a difference. If the world moved, there is nothing to learn
about your judgement, but perhaps about the shape. If a level sinks each time
that you look, it is not a flat number, and chapter 4 has a better shape for
it. If the number was wrong from the start, find the question of chapter 6 that
had the wrong answer.

Use these commands for the other corrections:

| What was wrong | What to write |
|---|---|
| The level of a thing, or its shape | `revise`, with the price that is true now |
| What a piece of work does for a goal | `link` again, which replaces the first link |
| The last day of a linked piece of work | `revise --deadline`, and then `link` again |
| It is not done after all | `reopen` |
| Nobody needs it any more | `cancel` |

None of them removes what was there before.

## How do you notice?

Ada noticed because she went to the practice. A wrong number does not announce
itself. These are the signs of one:

- **A goal went up, and nobody looked.** Each time that you mark something as
  done, look at the goal itself soon after, and not at its number.
- **Something is first for weeks, and you never do it.** Either the number is
  too low, or you avoid something that matters. Both are worth knowing. Ask
  which of the two you would tell a friend.
- **You did something that was far down in the list, and it was right.** You
  know something that the list does not.
- **You are surprised.** A letter, a call or a complaint is about a thing that
  the list put at 0.80.

## Do it with your own work

If your store is new, your numbers are too young to be wrong in this way.
Still, one of them probably is. Go and look at one of your things today: open
the letters, count, ask the person. Choose the thing for which you were least
sure.

If the bicycle is in a worse state than you thought, it looks like this:

```console
$ cd mine
$ prodrome revise bicycle --priority 45 --note "The brake at the back does not hold"
$ prodrome show bicycle
$ cd ..
```

In the output, the line `spec` has the old shape and the new one, each with the
moment from which it holds.

Then write a date into your calendar, a month from today. On that day, ask for
today's list with `prodrome list --at`, and put it beside the list of that day.
For each piece of work that you finished, ask whether it did what you promised.
Two or three of these are enough to tell you whether you promise too much.
