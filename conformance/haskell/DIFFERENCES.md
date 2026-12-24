# Where this program and the reference disagree

Each entry gives the smallest input that shows the difference, what the
SPEC says, and which side this program takes. The checker fails when a row of
the vectors disagrees.

The entries below come from the comparison with the command line on random
stores (`compare/`). An event in an input is written without the fields that
have no effect. An entry keeps its number when another entry is removed.


## 6. One damaged object hides an early instant everywhere

- **Input** (seed 5093): `Completed(c, 2026-01-02, ada)`, and
  `Reopened(c, 2026-01-01, bob)` that rests on it, with `bob` untrusted. The
  file of another object, on which neither of them rests, is damaged.
- **The command line:** `verify` reports the damaged object, and does not report
  that the `Reopened` is `dated`. Without the damage it reports it.
- **This program:** it reports `dated` in both cases.
- **The SPEC:** §3 limits `dated` and `below` to the history. The two events are
  in the history, because the store holds all that they rest on.
- **Judgement:** the command line is probably wrong. A person who repairs a store
  sees the early event only after the last repair (question 7).

## 9. A course that can be missed

- **Input** (seed 139194): `d = Decay(0.55, 0.05, 2026-01-03T17:00:00, 3 days)`
  and `a = Ref(d)`, asked at 2026-01-08.
- **The command line:** the price of `a` is 1.0, because the decay is missed. The
  link of `a` is that decay at every instant.
- **This program:** `a` is not missed, because its function is a `Ref` as it is
  stored.
- **The SPEC:** §7.6 does not say which function is a decay that can be missed
  (question 39).
- **Judgement:** the text is unclear, and both programs are probably wrong. In
  both programs, a deadline that was revised once is never missed.
