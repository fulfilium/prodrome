// The page of a todo on a loop, and of a todo that does not link, typesets:
// `read` gives an explanation tree only where the link of the todo holds a
// term at the page's instant, because `typst/lib.typ`'s `explanation` reads a
// tree's `kind`, and a standing has none. For a todo on a loop, the row keeps
// the path of the loop with its text, which the page shows beside `∅`. The
// core here is a stand-in that answers as prodrome-wasm does.
//
// The first store is one legacy store with three todos:
//
// - `a = Ref(a)`, on a loop at every instant;
// - `b = Ref(ghost)`, which does not link, because no event names `ghost`;
// - `c = Flat(0.5)`, a closed term.
//
// Three more stores each hold one loop: a loop of two todos, a loop through
// a moved step, and a loop across two prodromes. Their rows' `loop` objects
// are the ones that
// `wire/src/entry.rs::three_loops_cross_with_their_steps_and_their_text`
// pins. The answers of `link_node` and `explain` are the ones that
// `wasm/src/reference.rs::a_node_links_to_the_json_of_its_standings` pins.
// `viewer/build.sh` bundles this file with esbuild and runs it with node, so
// `nix build .#prodrome-viewer` fails when it fails.

import { read, treeOf, type Core, type Entry, type ExplainAnswer, type LoopPath } from "../src/view";
import { naive } from "../src/time";

const flat = { kind: "flat", value: 0.5 };
const onLoop = { kind: "linked", head: { standing: "loop" }, knots: [] };
const AT = "2026-09-27T12:00:00";

/** The standing of a link's JSON: its head, or `term` for a closed term. */
function standing(term: string): "loop" | "unknown" | "term" {
  const parsed = JSON.parse(term) as { kind: string; head?: { standing: "loop" | "unknown" } };
  return parsed.kind === "linked" && parsed.head !== undefined ? parsed.head.standing : "term";
}

/** An open row of `todo` with the value and the loop that a reading gives it. */
function row(todo: string, value: Entry["value"], loop: LoopPath | null): Entry {
  return {
    todo,
    state: "open",
    at: "",
    claimed: "",
    value,
    unlinked: null,
    loop,
    unconfirmed: false,
    conflicts: {},
    content: null,
    spec: "",
    stream: [],
    begun: "2026-09-01T12:00:00",
  };
}

/** A stand-in core over one store: each todo's function, its link, and the rows. */
function standIn(functions: Record<string, unknown>, links: Record<string, unknown>, entries: Entry[]): Core {
  return {
    Todos: class {
      constructor() {
        throw new Error("not used");
      }
    } as unknown as Core["Todos"],
    entries: () =>
      JSON.stringify({ at: AT, entries, order: entries.map((entry) => entry.todo), records: {}, created: {} }),
    fold: () => JSON.stringify({ env: {}, functions, history: {}, stream: {} }),
    link_node: (_genesis, key) => JSON.stringify(links[key]),
    fulfillment: (term) => {
      const kind = standing(term);
      if (kind === "unknown") throw new Error("does not link");
      return kind === "loop" ? undefined : 0.5;
    },
    explain: (term) => {
      const kind = standing(term);
      const answer: ExplainAnswer =
        kind === "loop"
          ? { standing: "loop", value: null }
          : kind === "unknown"
            ? { standing: "unknown", nodes: ["ghost"], value: null }
            : flat;
      return JSON.stringify(answer);
    },
    series_knots: (term) =>
      JSON.stringify(
        standing(term) === "unknown"
          ? { knots: [], exact: true, unlinked: [{ from: "x", to: "y", nodes: ["ghost"] }] }
          : { knots: [["2026-09-12T12:00:00", standing(term) === "loop" ? null : 0.5]], exact: true },
      ),
  };
}

const failures: string[] = [];
const check = (ok: boolean, what: string) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures.push(what);
};

const first = standIn(
  { a: { kind: "ref", todo: "a" }, b: { kind: "ref", todo: "ghost" }, c: flat },
  { a: onLoop, b: { kind: "linked", head: { standing: "unknown", nodes: ["ghost"] }, knots: [] }, c: flat },
  [],
);
const { view } = read(first, [], naive(AT), null, "every", "[]", null);
check(view.explain.c !== undefined, "a closed term has its explanation");
check(view.explain.a === undefined, "a todo on a loop has no explanation tree");
check(view.explain.b === undefined, "a todo that does not link has no explanation tree");
check(
  Object.values(view.explain).every((tree) => typeof (tree as { kind?: unknown }).kind === "string"),
  "every tree that a page typesets has a kind",
);
check(view.marks.a?.values.every((v) => v === null) === true, "a todo on a loop reads ∅ on its trace");
check(view.marks.b?.values.every((v) => v === null) === true, "a todo that does not link has no value on its trace");
check(treeOf({ standing: "loop", value: null }) === null, "treeOf: a loop is no tree");
check(treeOf({ standing: "unknown", nodes: ["ghost"], value: null }) === null, "treeOf: unknown is no tree");
check(treeOf({ kind: "flat", value: 0.5 }) !== null, "treeOf: a term is its tree");

// THE THREE LOOPS. Each store's row on a loop reaches the page with its path
// and its text unchanged, and with no explanation tree.
const other = "2".repeat(64);
const loops: { name: string; functions: Record<string, unknown>; genesis: string | null; loop: LoopPath }[] = [
  {
    name: "a loop of two",
    functions: { a: { kind: "ref", todo: "b" }, b: { kind: "ref", todo: "a" } },
    genesis: null,
    loop: {
      from: "a",
      steps: [
        { to: "b", read: "same-instant" },
        { to: "a", read: "same-instant" },
      ],
      text: "on a loop: a → b → a; to end the loop, revise a or b to remove its reference",
    },
  },
  {
    name: "a loop through a moved step",
    functions: {
      a: { kind: "shift", delta: { days: -1 }, term: { kind: "ref", todo: "b" } },
      b: { kind: "ref", todo: "a" },
    },
    genesis: null,
    loop: {
      from: "b",
      steps: [
        { to: "a", read: "same-instant" },
        { to: "b", read: "moved" },
      ],
      text: "on a loop: b → a → b (read at another time); to end the loop, revise b or a to remove its reference",
    },
  },
  {
    name: "a loop across two prodromes",
    functions: { p: { kind: "refIn", store: "there", entity: "c" } },
    genesis: "1".repeat(64),
    loop: {
      from: "p",
      steps: [
        { to: `${other}/c`, read: "same-instant" },
        { to: "p", read: "same-instant" },
      ],
      text: `on a loop: p → ${other}/c → p; to end the loop, revise p or ${other}/c to remove its reference`,
    },
  },
];
for (const { name, functions, genesis, loop } of loops) {
  const links = Object.fromEntries(Object.keys(functions).map((todo) => [todo, onLoop]));
  const core = standIn(functions, links, [row(loop.from, "absent", loop)]);
  const { view: page } = read(core, [], naive(AT), loop.from, "focus", "[]", genesis);
  const shown = page.entries.find((entry) => entry.todo === loop.from);
  check(JSON.stringify(shown?.loop) === JSON.stringify(loop), `${name}: the row keeps the path and its text`);
  check(shown?.value === "absent", `${name}: the row reads absent`);
  check(page.explain[loop.from] === undefined, `${name}: no explanation tree`);
  check(page.marks[loop.from]?.values.every((v) => v === null) === true, `${name}: ∅ on the trace`);
}

if (failures.length > 0) throw new Error(`view: ${failures.length} checks failed`);
