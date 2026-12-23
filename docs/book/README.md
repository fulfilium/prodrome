# How much does it matter?

*A short book about putting numbers on your own work.*

You have more to do than you have time for. Any list can hold it. This book is
about the harder part: how to say how much each thing matters, so that the
list puts the right one first, today and three weeks from now.

The book is for a person who can type a command in a terminal, and who has
never seen this project. You do not need to be a programmer. Read it from the
front to the back, because each chapter uses the ones before it. Every
chapter starts with a situation, reaches one idea, and ends with something
that you do with your own work.

## Before you start

The book uses one program, `prodrome`. The
[README of the project](../../README.md#installation) describes how to install it.

Make an empty directory for the book, and start each chapter there. A chapter
makes its own directories inside it. Then tell the program your name. It
writes the name beside everything that you add. The people in the book do the
same, and the first of them is called Ada:

```console
$ export PRODROME_ACTOR=ada
```

Many commands in the book have an option such as `--at 2026-09-07`. The people
in the book live on fixed days, so that you see the same numbers as they do
when you type the same commands. Leave the option out for your own work. The
program then uses the clock of your computer.

After you type a command that writes something, the program prints one or more
long names, such as `4bf5d299…`. The book does not show them. You need them
for nothing here.

## Contents

1. **[A number for how well something is](01-a-number-for-how-well.md).** Ada has a balcony with tomatoes, and
   says how they are doing with one number from 0 to 1. The chapter explains
   what the number means, why it belongs to a day, and why a low number comes
   first in the list. You make your own store and rate three things.
2. **[What a piece of work does for a goal](02-what-a-todo-does-for-a-goal.md).** Two repairs in a shared kitchen
   each promise to close half of what is missing. Together they do not close
   all of it. The chapter shows why a piece of work closes a *share* of what
   is missing, and why the program does not add points. You link one piece of
   work to one goal.
3. **[A group and its worst member](03-a-group-and-its-worst-member.md).** A small open-source release has good
   code, good tests and no instructions. Its average is fine, and nobody can
   use it. The chapter shows why a group is not the sum of its members, and
   how the worst one pulls the whole down. You make one group.
4. **[Shapes over time](04-shapes-over-time.md).** A garden has a deadline, a slow decay, a chore that
   repeats, a wait for somebody else, and a thing that is only good for a
   while. Each one gets its curve. You find which of the five shapes your own
   things have.
5. **[Urgent and important](05-urgent-and-important.md).** A bill is due tomorrow, and a friendship has been
   quiet for a year. The chapter shows how the list tells the two apart, and
   what the price of a piece of work means. You read your list for three days.
6. **[Finding the number](06-finding-the-number.md).** Ada moves to another
   flat, and then helps with a school play. She starts with a blank page, gets
   the numbers wrong, notices, and repairs them. The chapter describes
   four questions to ask yourself, and what to do when two answers do not
   agree. You price five things of your own.
7. **[When the number was wrong](07-when-the-number-was-wrong.md).** A month later, one of Ada's numbers turns
   out to be false. She corrects it, and the old list stays what it was. You
   look for one wrong number in your own list.
8. **[Two people, two copies](08-two-people-two-copies.md).** Two people who share a kitchen write on two
   computers while neither is connected. The chapter shows what each one sees
   when the copies meet. You try it with a copy of your own store.
9. **[The same ideas in the words of the specification](09-the-same-ideas-in-the-specification.md).** Each idea of the book
   has a name and an exact rule in `SPEC.md`. The chapter shows them side by
   side, so that you can read on there.

The commands, the outputs and the curves of this book are checked by a test.
If the program changes what it prints, the test fails until the book is
corrected.
