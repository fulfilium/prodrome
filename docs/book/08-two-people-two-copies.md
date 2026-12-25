# 8. Two people, two copies

Ada and Ben share a kitchen. They keep one list for it, and each of them has a
copy on their own computer. On Saturday, Ada takes hers on a train without a
connection. Ben stays at home, where the connection is down as well. Both of
them write. On Monday the two copies meet.

This looks like the start of a quarrel. Which copy is the right one? In this
chapter, the answer is both.

## One list, twice

In the book, two directories stand for the two computers. Ada makes the list,
and Ben gets a copy of the whole directory:

```console
$ prodrome init at-ada
$ prodrome add fridge --store at-ada --body "The fridge is clean" --priority 60 --at 2026-05-04
$ prodrome add bins --store at-ada --body "The bins are out" --priority 50 --at 2026-05-04
$ prodrome add room --store at-ada --body "The kitchen is pleasant" --all-of fridge,bins --at 2026-05-04
$ cp -r at-ada at-ben
```

The option `--store` names the directory, so that we do not have to walk
between the two. Ben has to start with a copy and not with an `init` of his
own. Each `init` makes a new list, and two lists that began apart stay two
lists.

On Saturday, Ada opens the fridge before she leaves, and finds that something
is growing in it. On the train she writes that down, and a new thing as well:

```console
$ prodrome revise fridge --store at-ada --priority 30 --at 2026-05-09
$ prodrome add salt --store at-ada --body "Buy salt" --priority 70 --at 2026-05-09
$ prodrome revise room --store at-ada --all-of salt --at 2026-05-09
```

On Sunday, Ben takes out the bins. He looks into the fridge too, sees an old
cheese, and does not look behind it. The option `--actor` says who writes:

```console
$ prodrome done bins --store at-ben --actor ben --at 2026-05-10
$ prodrome revise fridge --store at-ben --actor ben --priority 50 --at 2026-05-10
```

On Monday, each of them sees only their own weekend:

```console
$ prodrome list --store at-ada --at 2026-05-11
4 open at 2026-05-11T00:00:00 — standing behind every writer — priced against the root room
0.620  fridge  The fridge is clean
0.973  bins    The bins are out
0.994  salt    Buy salt
0.380  room    The kitchen is pleasant
$ prodrome list --store at-ben --at 2026-05-11
2 open at 2026-05-11T00:00:00 — standing behind every writer — priced against the root room
0.586  fridge  The fridge is clean
0.586  room    The kitchen is pleasant
```

## The copies meet

Nothing that they wrote changed anything that was there. Every command of this
book only adds. What it adds is a new small file in the directory `objects`,
and no file in there is ever changed. So to bring two copies together, you put
the files of both into one place:

```console
$ cp at-ben/objects/* at-ada/objects/
$ cp at-ada/objects/* at-ben/objects/
$ prodrome list --store at-ada --at 2026-05-11
3 open at 2026-05-11T00:00:00 — standing behind every writer — priced against the root room
0.468  fridge  The fridge is clean
0.994  salt    Buy salt
0.391  room    The kitchen is pleasant
$ prodrome list --store at-ben --at 2026-05-11
3 open at 2026-05-11T00:00:00 — standing behind every writer — priced against the root room
0.468  fridge  The fridge is clean
0.994  salt    Buy salt
0.391  room    The kitchen is pleasant
```

The two lists are the same, line by line. It does not matter who copied first,
or whether a file was copied twice: the same files give the same list. Two
files with the same name always have the same content, because the name is
computed from the content. So a copy cannot destroy anything.

In real life, you do not carry files around by hand. If the directory is in a
git repository, `git pull` and `git push` do the same thing, and git never
finds a conflict in it, since nobody changes a file that is there.

Look at what became of the weekend. The bins are done, although Ada's copy knew
nothing about it. The salt is there, although Ben had never heard of it. They
wrote about different things, so there is nothing to decide. This is what
happens almost always.

## Two numbers for one fridge

The fridge is the exception. Ada said 0.30, and Ben said 0.50. Which one
counts?

You might expect the later one, which is Ben's. But why would it? Ben wrote on
Sunday, but he had not seen what Ada wrote on Saturday. He did not correct her.
He did not know that there was anything to correct. A later clock does not mean
that somebody knew more.

So the program keeps both numbers, and until somebody decides, it counts with
the lower one. This is the careful choice. If Ada is right and the list shows
0.50, the thing in the fridge grows for another week. If Ben is right and the
list shows 0.30, somebody opens the fridge once for nothing.

The list does not say that there are two numbers. The command `show` does:

```console
$ prodrome show fridge --store at-ada --at 2026-05-11
```

It prints a line that begins with `conflict:spec` and names the two files that
disagree. The line `spec` holds both numbers, in a `Least`, which means the
lowest of them.

Then the two stand in front of the fridge together. Ben looks behind the
cheese. They agree on 0.35, and either of them writes it:

```console
$ prodrome revise fridge --store at-ben --actor ben --priority 35 --at 2026-05-11T19:00:00
$ prodrome list --store at-ben --at 2026-05-11T19:00:00
3 open at 2026-05-11T19:00:00 — standing behind every writer — priced against the root room
0.541  fridge  The fridge is clean
0.989  salt    Buy salt
0.452  room    The kitchen is pleasant
```

Now the new number does replace the two old ones. The difference is not the
clock. Ben's copy held both numbers when he wrote, so this time he knew what he
replaced. The program stores with each number which earlier ones the writer
had. This is how it can tell a correction from a disagreement.

There is one price for this. If you write a new number just to end the
conflict, and do not talk to the other person, the program believes you. It
cannot know that you never looked.

## The same thing twice

What if both had written "Buy salt", one on the train and one at home? If both
chose the name `salt`, it is one todo, with two writers. If one of them chose
the name `buy-salt`, there are two todos, and the program cannot know that they
mean the same. Somebody closes one of them with `cancel`.

Under one name, the two texts can differ. The program then reports the
difference, as it does for two numbers. Here each of them also wrote a longer
text with `--detail`:

```console
$ prodrome init soap-ada
$ cp -r soap-ada soap-ben
$ prodrome add soap --body "Buy soap" --detail "The green one" --store soap-ada --actor ada --at 2026-05-16
$ prodrome add soap --body "Buy soap" --detail "Any, but no scent" --store soap-ben --actor ben --at 2026-05-16
$ cp soap-ben/objects/* soap-ada/objects/
$ prodrome show soap --store soap-ada
```

This prints a line that begins with `conflict:content`. The command `restate`
settles it, as `revise` settles two numbers:

```console
$ prodrome restate soap --body "Buy soap" --detail "The green one, it has no scent" --store soap-ada --actor ada --at 2026-05-17
```

The program also reports it when they wrote only the short text with `--body`.
The list then shows both texts, with `|` between them. One case is different.
If only one of them wrote a longer text, that person's two texts take the place
of the other short text, and the program reports nothing. The other text is
still in the files.

The same command changes the text of a thing when nobody disagrees.

## Whom do you believe?

At the top of each list stand the words "standing behind every writer". The
list takes what Ben wrote as it takes what Ada wrote. A reader can choose
otherwise. If Ada wants to see for herself before she believes that the bins
are out:

```console
$ prodrome list --store at-ben --untrusted ben --at 2026-05-11
4 open at 2026-05-11T00:00:00 — untrusted: ben — priced against the root room
0.620  fridge  The fridge is clean
0.973  bins    The bins are out  [claimed completed]
0.994  salt    Buy salt
0.380  room    The kitchen is pleasant
```

Ben's word about the bins is still there, as a claim, and the bins stay open.
The fridge counts with Ada's number. This changes nothing in the files. It is
only one way of reading them. In a shared kitchen, this would be rude. It is
made for a list in which a program writes too, and you want to look at what it
did before you accept it.

If you want to share a list with somebody later, some choices have to be made
on the first day, such as the names of the writers and what goes into which
list. The guide [A store you can share
later](../guide-a-store-you-can-share-later.md) describes them.

## Do it with your own list

Be two people for five minutes. Copy your store, disagree with yourself, and
bring the copies together:

```console
$ cp -r mine mine-too
$ prodrome revise bicycle --store mine --priority 40
$ prodrome revise bicycle --store mine-too --priority 55 --actor ben
$ cp mine-too/objects/* mine/objects/
$ prodrome show bicycle --store mine
```

Find the line `conflict:spec`. Before you look at the line `price`, say which
number it has. Then settle it:

```console
$ prodrome revise bicycle --store mine --priority 50
$ prodrome show bicycle --store mine
```

If you share a home, a garden or a project with somebody, there is a second
exercise. Let both of you write a number for the same three things, without
talking. Then compare. Two numbers that are far apart are rarely about the
number. One of you has seen something that the other has not.
