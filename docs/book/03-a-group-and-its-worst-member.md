# 3. A group and its worst member

Ada has written a small program that prints recipe cards, and she wants to give
it to the world. On the 4th of May she asks how ready it is. The code does what
it says: 0.90. The tests catch mistakes: 0.90. Nobody but Ada knows how to
install it: 0.15.

How ready is the release? The average of the three numbers is 0.65. That sounds
like a good start. But a stranger who finds the program today cannot use it at
all, however good the code is. For the stranger, the release is about as good
as its worst part.

## A group

A *group* is a todo whose level comes from other todos, its *members*. The
option `--all-of` names them:

```console
$ prodrome init recipes
$ cd recipes
$ prodrome add code --body "The code does what it says" --priority 90 --at 2026-05-04
$ prodrome add tests --body "The tests catch mistakes" --priority 90 --at 2026-05-04
$ prodrome add manual --body "A stranger can install it" --priority 15 --at 2026-05-04
$ prodrome add ready --body "The release is ready" --all-of code,tests,manual --at 2026-05-04
$ prodrome list --groups --at 2026-05-04
4 open at 2026-05-04T00:00:00 — standing behind every writer — priced against the root ready — each group by its rule
0.197  ready  all of code, tests, manual  [reads 0.197]
0.213    manual  A stranger can install it
1.000    code  The code does what it says
1.000    tests  The tests catch mistakes
```

With the option `--groups`, the list shows each group with its members under
it. The number of a group is its level. The release is at 0.197, close to the
0.15 of the manual and far from the average.

The number of a member means something new here. It is no longer the level of
the code or of the manual. It is a *price*. It compares the group as it is with
the group as it would be if this one member were perfect. The manual has the
price 0.213, so the release today is about one fifth of what it could be with a
perfect manual. The code has the price 1.000. If you made the code perfect
today, the release would be where it is now. The lowest price comes first,
because that is where the work changes the most. Chapter 5 says more about
prices.

## Why not the sum, and why not the average

A sum has the fault that you know from chapter 2: three good parts would be
more than full. An average stays below 1, but it has another fault. It lets one
part pay for another. In an average, the code can go from 0.90 to 1 and make up
for a manual that gets worse. A stranger who cannot install the program gets
nothing from that.

So the group takes a mean that leans toward the lowest member. When one member
is bad, the group is near that member, whatever the others do. When all members
are good, the group is good. When all of them have the same level, the group
has that level too.

You can see what this does to the work. Ada has two ideas for today. She can
write the instructions, which brings the manual to 0.70. Or she can polish the
code, from 0.90 to 0.97.

```console
$ prodrome add write --body "Write the instructions" --at 2026-05-04
$ prodrome link write manual --done 0.7 --at 2026-05-04
$ prodrome add polish --body "Polish the code" --at 2026-05-04
$ prodrome link polish code --done 0.97 --at 2026-05-04
$ prodrome list --at 2026-05-04
6 open at 2026-05-04T00:00:00 — standing behind every writer — priced against the root ready
0.246  write   Write the instructions
1.000  tests   The tests catch mistakes
1.000  polish  Polish the code
0.900  code    The code does what it says
0.150  manual  A stranger can install it
0.197  ready   The release is ready
```

Now that `write` holds the manual down, the list prices `write`, and the manual
stands below with its level. Polishing is what Ada likes. It has the price
1.000.

After she writes the instructions, the weakest part is not far below the others
any more, and the rest starts to count:

```console
$ prodrome done write --at 2026-05-05
$ prodrome list --at 2026-05-05
5 open at 2026-05-05T00:00:00 — standing behind every writer — priced against the root ready
0.866  manual  A stranger can install it
0.981  tests   The tests catch mistakes
0.986  polish  Polish the code
0.900  code    The code does what it says
0.803  ready   The release is ready
```

This is what the worst member does. It pulls the whole group down, and it takes
the first place in the list. As it gets better, it lets go, and the others get
their turn. You do not have to plan that order. It follows from what is worst.

The group that no other group names is called the *root*. It stands for "all of
this together goes well", and the first line of the list names it. The list
gives prices only if there is one root. So put everything that matters under
one group, and make smaller groups inside it when a part has parts of its own.

## When the default does not fit

The rule "all of" is right for most groups. Three options change it. Each one
is an answer to a question about a member or a group.

**Could the group live without this member?** Ada adds an icon to the release.
Today there is no icon, so its level is 0.05. With the plain rule, a missing
icon ruins the release:

```console
$ prodrome add icon --body "The program has an icon" --priority 5 --at 2026-05-05T10:00:00
$ prodrome revise ready --all-of icon --at 2026-05-05T10:00:00
$ prodrome list --groups --at 2026-05-05T10:00:00
6 open at 2026-05-05T10:00:00 — standing behind every writer — priced against the root ready — each group by its rule
0.071  ready  all of code, tests, manual, icon  [reads 0.071]
0.085    icon  The program has an icon
1.000    manual  A stranger can install it
1.000    tests  The tests catch mistakes
0.900    code  The code does what it says
not in the tree:
1.000    polish  Polish the code
```

That is false. A program without an icon is a little less nice. The option
`--offset` gives the lowest level that the group sees for this member. With
0.7, a missing icon counts as 0.7 at worst, so it can still take something
away, but it cannot ruin the release:

```console
$ prodrome revise ready --all-of icon --offset 0.7 --at 2026-05-05T11:00:00
$ prodrome list --groups --at 2026-05-05T11:00:00
6 open at 2026-05-05T11:00:00 — standing behind every writer — priced against the root ready — each group by its rule
0.776  ready  all of code, tests, manual, icon (offset 0.7)  [reads 0.776]
0.919    manual  A stranger can install it
0.929    icon  The program has an icon
0.988    tests  The tests catch mistakes
0.900    code  The code does what it says
not in the tree:
0.991    polish  Polish the code
```

On a group, `revise --all-of` adds the member that it names, or changes how it
counts. The other members stay as they are.

**Does one member count for more than another?** The option `--weight` says how
many members this one counts as. The usual weight is 1. A tests member with the
weight 2 counts as if there were two of it. Use it rarely. The lowest level
usually decides, and a weight does not change which one is lowest.

```console
$ prodrome revise ready --all-of tests --weight 2 --at 2026-05-05T12:00:00
```

**Can one member make up for another?** Sometimes it can. A free evening is
good if there is a good film *or* good company, and a bad film with good
friends is still a good evening. The option `--exponent 0` gives the group the
rule "most of". Then a high member makes up for a part of what a low one lacks.
A number from 0 down to -32 says how far the group leans toward its lowest
member. "All of" is -4.

```console
$ prodrome add film --body "The film is good" --priority 20 --at 2026-05-05
$ prodrome add friends --body "The company is good" --priority 90 --at 2026-05-05
$ prodrome add evening --body "A good evening" --all-of film,friends --exponent 0 --at 2026-05-05
$ prodrome revise ready --all-of evening --offset 0.9 --at 2026-05-05T13:00:00
$ prodrome list --groups --at 2026-05-05T13:00:00
9 open at 2026-05-05T13:00:00 — standing behind every writer — priced against the root ready — each group by its rule
0.812  ready  all of code, tests (weight 2), manual, icon (offset 0.7), evening (offset 0.9)  [reads 0.812]
0.937    manual  A stranger can install it
0.944    icon  The program has an icon
0.980    tests  The tests catch mistakes
0.900    code  The code does what it says
0.424    evening  most of film, friends  [reads 0.424]
0.996      film  The film is good
1.000      friends  The company is good
not in the tree:
0.993    polish  Polish the code
```

With "all of", the evening would be near the 0.20 of the film.

Ada notices that an evening with friends has nothing to do with a release. She
takes it out again with `--without`:

```console
$ prodrome revise ready --without evening --at 2026-05-05T14:00:00
$ prodrome cancel evening --at 2026-05-05T14:00:00
$ cd ..
```

The command `cancel` closes a todo that nobody will do. The words and the
levels stay in the store, but the list does not show it any more.

If you are not sure about one of these options, leave it out. The question
"what happens to the whole if this one fails completely?" is the one that is
worth your time. If the answer is "the whole fails", the default is right. If
the answer is "it is a pity", use `--offset`.

## Do it with your own things

Go to your own store, and put your three things from chapter 1 under one group.
For example, with the bicycle and two others:

```console
$ cd mine
$ prodrome add sleep --body "I sleep enough" --priority 50
$ prodrome add letters --body "I have answered my letters" --priority 70
$ prodrome add life --body "Things go well" --all-of bicycle,sleep,letters
$ prodrome list --groups
$ cd ..
```

Then ask for each member: if this one were at 0, would the whole be near 0? For
at least one of the three, the answer is probably no. Say how bad the whole
would be, and give that member this number with `--offset`. If the unanswered
letters could never bring the whole below 0.50, it looks like this:

```console
$ cd mine
$ prodrome revise life --all-of letters --offset 0.5
$ prodrome list
$ cd ..
```

Which piece of work from chapter 2 comes first, and which member pulls the
group down? They should belong together. If they do not, find out which number
makes the difference.
