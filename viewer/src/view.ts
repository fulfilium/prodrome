// FROM OBJECTS TO THE DATA A PAGE TYPESETS — one pure function, run in the
// browser against the core compiled to WebAssembly.
//
// Nothing here evaluates FPL. Every number is one the core answered:
// `entries` composes the rows (SPEC §6.7), `fold` gives each todo's function
// and the environment, `link` closes a function over the others, and
// `fulfillment`, `series_knots` and `explain` read it. The core reads each
// store with its definitions (SPEC §4), so a function that calls a body
// links to the body's expansion, and `explain` explains the expanded term. What this file adds is
// WHICH instants to ask about — the thirty days of the trace, fifteen back
// and fifteen ahead — and the shape `typst/lib.typ` reads. A value is a number or `∅`
// (`null`): a term with no value at an instant, never read as a number.

import { DAY, iso, naive, plus, type Naive } from "./time";

/** The part of prodrome-wasm's `Todos` class this reads: one set of objects, read once. */
export interface Replica {
  tips(): string;
  since(tips: string): string;
  entries(at: string | null | undefined, untrusted: string): string;
  prices(at: string | null | undefined, untrusted: string): string;
  free(): void;
}

/** The part of prodrome-wasm this reads — the glue module satisfies it. */
export interface Core {
  Todos: new (objects: string) => Replica;
  entries(objects: string, at: string | null | undefined, untrusted: string): string;
  fold(objects: string, at: string | null | undefined, untrusted: string): string;
  link_nodes(genesis: string | null, stores: string): string;
  fulfillment(term: string, now: string, env: string): number | undefined;
  explain(term: string, now: string, env: string): string;
  series_knots(term: string, from: string, to: string, history: string): string;
}

/** One object as the site serves it: its name and its canonical print. */
export interface ObjectIn {
  hash: string;
  text: string;
}

/**
 * The path of a loop of references (SPEC §7.2): from the todo, each step to
 * the todo that a reference names, the last step back to the todo. A step
 * is `same-instant`, or `moved` where a constructor that moves time holds
 * the reference. `text` is the path and the revise that ends the loop, in
 * the words that `prodrome show` prints after `absent: `
 * (`view::Loop` in `prodrome-reading`). The page shows `text`, and formats no step
 * itself.
 */
export interface LoopPath {
  from: string;
  steps: { to: string; read: "same-instant" | "moved" }[];
  text: string;
}

/**
 * One body that a row's function calls (SPEC §7.5), as `prodrome-wire`'s
 * `json_calls` gives it: the body's hash; the word that `prodrome show`
 * prints for it, a name, a name in conflict (printed with `?`) or none
 * (printed as `#` and 8 characters of the hash); the words of the store
 * whose register reads the body and no other; and the line that `show`
 * prints for it.
 */
export interface Call {
  definition: string;
  head: { kind: "name"; word: string } | { kind: "conflict"; word: string } | { kind: "none" };
  names: string[];
  text: string;
}

/** The words of one prodrome, as `definitions` holds them: each word with the hashes that it names. */
export interface Defined {
  genesis: string | null;
  names: Record<string, string[]>;
}

/** An §6.7 row, as prodrome-wasm's `entries` puts it on the wire. */
export interface Entry {
  todo: string;
  state: string;
  at: string;
  claimed: string;
  /** A number, `"absent"` where the function reads ∅, `null` where it does not link. */
  value: number | "absent" | null;
  /**
   * Why the function does not link, or `null`: each todo that the stores do
   * not hold, and each call that did not expand (a body that the store does
   * not hold, a call that does not fit its body, or one that costs more than
   * the limit), in the words that `prodrome show` prints after
   * `does not link: ` (`view::Unlinked` in `prodrome-reading`). The page
   * shows the text, and formats no finding itself.
   */
  unlinked: string | null;
  /** The path of the loop through the todo where it is on one and reads `"absent"`, else `null`. */
  loop: LoopPath | null;
  unconfirmed: boolean;
  conflicts: Record<string, string[]>;
  content: string | null;
  spec: string;
  stream: string[];
  /** The instant of the todo's first event of any kind: the todo exists from it on (SPEC §6.7). */
  begun: string;
  /**
   * The function as `prodrome show` prints it, each call by its word:
   * `claim(0.7, 0.4)`, and not the expansion of its body. It is `spec` for
   * a function with no call. The page shows it, and formats no call itself.
   */
  shown: string;
  /** Each body that the function calls, in the order of its first call. */
  calls: Call[];
  /** Why a call of the function does not expand at the instant, with the word beside the hash, or `null`. */
  unexpanded: string[] | null;
  /** The references in force at the instant (`store` is `null` for the row's own store). */
  waits: { store: string | null; entity: string }[];
}

/**
 * Where an item stands at the instant of a reading:
 *
 * - `later`: no event of the item is dated at or before the instant, so the
 *   item does not exist yet (SPEC §6.7, law 87);
 * - `open`: the item exists, and its state is `open`;
 * - `closed`: the item exists, and its state is another state, such as
 *   `completed` or `cancelled`.
 */
export type Standing = "later" | "open" | "closed";

/**
 * The standing of a row at `at`. This is the one place where the viewer
 * decides whether an item is open. The list shows the `open` rows and the
 * `closed` rows, and the page of an item shows the same standing, so the
 * list and the page cannot disagree. A row's `begun` and `at` are ISO
 * instants of one length, so their order as text is their order in time.
 */
export function standing(entry: Entry, at: string): Standing {
  if (entry.begun > at) return "later";
  return entry.state === "open" ? "open" : "closed";
}

/** An §6.7 row with its standing at the instant of the reading: the row that the list and the item page read. */
export interface Item extends Entry {
  standing: Standing;
}

/**
 * What a todo's function refers to: a todo of its own store (`Ref`), or an
 * entity of the store whose genesis is `store` (`RefIn`, SPEC §7.2).
 */
export type Target = { kind: "home"; todo: string } | { kind: "other"; store: string; entity: string };

/** One store's reading: what a page typesets of it, and what each todo's function refers to. */
export interface Folded {
  view: View;
  targets: Record<string, Target[]>;
}

/**
 * What prodrome-wasm's `explain` answers for a link at an instant: the
 * explanation tree of the closed term in force (which has a `kind`), or,
 * where the link holds no term there, its standing: on a loop, or not
 * linked because of unknown todos.
 */
export type ExplainAnswer =
  | { standing: "loop"; value: null }
  | { standing: "unknown"; nodes: string[]; calls?: unknown[]; value: null }
  | { kind: string; value: number | null };

/**
 * The explanation tree that a page typesets, from `explain`'s answer: the
 * tree where the standing is a term, and none where the todo is on a loop or
 * does not link. For those two, the page says why from the row: the loop's
 * `text`, or the unknown todos in `unlinked` (`typst/lib.typ`'s
 * `_unexplained`). This is the one place that decides it.
 */
export function treeOf(answer: ExplainAnswer): unknown | null {
  return "standing" in answer ? null : answer;
}

/** A reading at one instant: a number, or `null` for ∅. */
export type Reading = number | null;

/** One event on a todo's timeline, from `fold`'s `stream`. */
export interface Marker {
  at: string;
  kind: string;
  actor: string;
  hash: string;
}

/**
 * A todo's trace: `values` evenly spaced from `back` days before now to
 * `ahead` days after it, both ends included, one of them at now.
 */
export interface Marks {
  back: number;
  ahead: number;
  values: Reading[];
}

/** What `typst/lib.typ` reads — see typst/README.md. */
export interface View {
  at: string;
  entries: Item[];
  /** The rows' todo ids in the core's list order (SPEC §6.7). */
  order: string[];
  records: Record<string, Record<string, unknown>>;
  /** Per todo, its first `Created`'s instant and its last one's text. */
  created: Record<string, { at: string; text: string }>;
  /** The words of each prodrome that holds a `Defined`, each with the hashes that it names: two or more in a conflict. */
  definitions: Defined[];
  marks: Record<string, Marks>;
  explain: Record<string, unknown>;
  history: Record<string, Marker[]>;
  /** The todo a page is about, if it is about one. */
  focus: string | null;
}

export const BACK_DAYS = 15;
export const AHEAD_DAYS = 15;
/** Samples a day: every six hours, so a day's shape shows and now is one of them. */
export const PER_DAY = 4;

interface Fold {
  env: unknown;
  /** Every todo the objects mention, its function or `absent`: what a ref links against. */
  functions: Record<string, unknown>;
  history: unknown;
  stream: Record<string, Marker[]>;
}

interface Knots {
  knots: [string, Reading][];
  exact: boolean;
}

/**
 * A curve read off its knots, straight between them, flat past the ends. No
 * line is drawn to or from ∅: between a knot with no value and any other, the
 * reading is ∅.
 */
function between(knots: [Naive, Reading][], at: Naive): Reading {
  if (knots.length === 0) return null;
  if (at <= knots[0][0]) return knots[0][1];
  for (let i = 1; i < knots.length; i++) {
    const [t1, v1] = knots[i];
    if (at <= t1) {
      const [t0, v0] = knots[i - 1];
      if (t1 === t0) return v1;
      if (v0 === null || v1 === null) return null;
      return v0 + ((v1 - v0) * (at - t0)) / (t1 - t0);
    }
  }
  return knots[knots.length - 1][1];
}

/**
 * The marks for one closed term. The future is asked of `fulfillment`
 * directly, under the environment as of now (nothing later is known); the
 * past is read off `series_knots`, which evaluates each knot against the
 * environment AS OF that knot — a dependency done yesterday was not done a
 * week ago.
 */
function marksOf(core: Core, closed: string, now: Naive, env: string, history: string): Marks {
  // `fulfillment` throws at an instant at which the link does not link: no value there.
  const at = (when: Naive): Reading => {
    try {
      return core.fulfillment(closed, iso(when), env) ?? null;
    } catch {
      return null;
    }
  };
  const from = plus(now, -BACK_DAYS * DAY);
  const past = JSON.parse(core.series_knots(closed, iso(from), iso(now), history)) as Knots;
  const knots = past.knots.map(([when, v]) => [naive(when), v] as [Naive, Reading]);
  const values: Reading[] = [];
  for (let i = -BACK_DAYS * PER_DAY; i <= AHEAD_DAYS * PER_DAY; i++) {
    const when = plus(now, (i * DAY) / PER_DAY);
    values.push(i < 0 ? between(knots, when) : at(when));
  }
  return { back: BACK_DAYS, ahead: AHEAD_DAYS, values };
}

/**
 * What a row waits on, from its `waits`: the references in force of its
 * function at the instant of the reading, as the core's walk (`fpl::steps`)
 * gives them, the reference of an entity argument of a call included. This
 * is what `prodrome show` names on its line `waits on`, so the page and the
 * command line name the same todos.
 */
function waitsOf(entry: Entry): Target[] {
  return (entry.waits ?? []).map((wait) =>
    wait.store === null
      ? { kind: "home", todo: wait.entity }
      : { kind: "other", store: wait.store, entity: wait.entity },
  );
}

/**
 * Which todos `read` explains. A page of the viewer shows one item, so it
 * asks for the explanation of its focus only. A program that writes the page
 * of every item asks for every explanation in one reading.
 */
export type Explained = "focus" | "every";

/**
 * Everything a page needs, read at `now`. `focus` names the todo that the
 * page is about (the item page), or is `null` for the list. `explained`
 * says whose explanation the view holds: the focus's only, or every todo's.
 *
 * `stores` is the set of prodromes that a link reads (SPEC §7.2): the
 * `prices` answer of every loaded store's objects, `[{genesis, env,
 * functions}]`, this store's own member included, and `genesis` names this
 * store's member (`null` for a legacy chain). A todo that waits on an entity
 * of another loaded store reads that entity's price, as the core's `entries`
 * over all the stores prices it (law 41).
 *
 * Throws what the core throws: objects that do not hash to their names, or do
 * not form a DAG, have no honest reading (see prodrome-wasm's `Read`). The
 * page hands it only the objects the core kept (stores.ts).
 */
export function read(
  core: Core,
  objects: ObjectIn[],
  now: Naive,
  focus: string | null,
  explained: Explained,
  stores: string,
  genesis: string | null,
): Folded {
  const sent = JSON.stringify(objects);
  const at = iso(now);
  const rows = JSON.parse(core.entries(sent, at, "[]")) as {
    at: string;
    entries: Entry[];
    order: string[];
    records: View["records"];
    created: View["created"];
    definitions?: View["definitions"];
  };
  const fold = JSON.parse(core.fold(sent, at, "[]")) as Fold;
  const env = JSON.stringify(fold.env);
  const history = JSON.stringify(fold.history);

  const marks: View["marks"] = {};
  const explain: View["explain"] = {};
  const refers: Folded["targets"] = {};
  // The link of every todo of the store, from one reading of the set: each
  // a closed term, or the schedule of its standings, which `fulfillment`,
  // `series_knots` and `explain` read. A set that the core refuses gives no
  // link here; each row says why it has no value.
  let links: Record<string, unknown>;
  try {
    links = JSON.parse(core.link_nodes(genesis, stores)) as Record<string, unknown>;
  } catch {
    links = {};
  }
  for (const todo of Object.keys(fold.functions)) {
    const linked = links[todo];
    if (linked === undefined) continue;
    const closed = JSON.stringify(linked);
    marks[todo] = marksOf(core, closed, now, env, history);
    if (explained === "every" || todo === focus) {
      const tree = treeOf(JSON.parse(core.explain(closed, at, env)) as ExplainAnswer);
      if (tree !== null) explain[todo] = tree;
    }
  }
  for (const entry of rows.entries) refers[entry.todo] = waitsOf(entry);

  const view = {
    at: rows.at,
    entries: rows.entries.map((entry) => ({ ...entry, standing: standing(entry, rows.at) })),
    order: rows.order,
    records: rows.records,
    created: rows.created,
    definitions: rows.definitions ?? [],
    marks,
    explain,
    history: fold.stream,
    focus,
  };
  return { view, targets: refers };
}
