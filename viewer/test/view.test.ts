// The page of a todo on a loop, of a todo that does not link, and of a todo
// priced by a call, typesets:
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
// pins. The answers of `link_nodes` and `explain` are the ones that
// `wasm/src/reference.rs::a_node_links_to_the_json_of_its_standings` pins.
// A store of a todo of each standing checks that `read` gives each row the
// standing of view.ts's `standing`, which the list and the item page read.
// `viewer/build.sh` bundles this file with esbuild and runs it with node, so
// `nix build .#prodrome-viewer` fails when it fails.

import { read, standing as standingAt, treeOf, type Core, type Entry, type ExplainAnswer, type LoopPath } from "../src/view";
import { naive } from "../src/time";

const flat = { kind: "flat", value: 0.5 };
const onLoop = { kind: "linked", head: { standing: "loop" }, knots: [] };
const AT = "2026-09-27T12:00:00";

/** The standing of a link's JSON: its head, or `term` for a closed term. */
function standing(term: string): "loop" | "unknown" | "term" {
  const parsed = JSON.parse(term) as { kind: string; head?: { standing: "loop" | "unknown" } };
  return parsed.kind === "linked" && parsed.head !== undefined ? parsed.head.standing : "term";
}

/** What the stand-in reads of a closed term: its value, and its explanation tree. */
interface Term {
  value: number;
  tree: { kind: string; value: number };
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
    shown: "",
    calls: [],
    unexpanded: null,
    waits: [],
  };
}

/**
 * A stand-in core over one store: each todo's function, its link, the rows,
 * and what it reads of each closed term (`Flat(0.5)` unless it is told).
 */
function standIn(
  functions: Record<string, unknown>,
  links: Record<string, unknown>,
  entries: Entry[],
  reading: Term = { value: 0.5, tree: flat },
  definitions: { genesis: string | null; names: Record<string, string[]> }[] = [],
): Core {
  return {
    Todos: class {
      constructor() {
        throw new Error("not used");
      }
    } as unknown as Core["Todos"],
    entries: () =>
      JSON.stringify({ at: AT, entries, order: entries.map((entry) => entry.todo), records: {}, created: {}, definitions }),
    fold: () => JSON.stringify({ env: {}, functions, history: {}, stream: {} }),
    link_nodes: () => JSON.stringify(links),
    fulfillment: (term) => {
      const kind = standing(term);
      if (kind === "unknown") throw new Error("does not link");
      return kind === "loop" ? undefined : reading.value;
    },
    explain: (term) => {
      const kind = standing(term);
      const answer: ExplainAnswer =
        kind === "loop"
          ? { standing: "loop", value: null }
          : kind === "unknown"
            ? { standing: "unknown", nodes: ["ghost"], value: null }
            : reading.tree;
      return JSON.stringify(answer);
    },
    series_knots: (term) =>
      JSON.stringify(
        standing(term) === "unknown"
          ? { knots: [], exact: true, unlinked: [{ from: "x", to: "y", nodes: ["ghost"] }] }
          : { knots: [["2026-09-12T12:00:00", standing(term) === "loop" ? null : reading.value]], exact: true },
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

// A STORE WITH DEFINITIONS AND CALLS. The functions, the links and the
// rows' values and reasons are the ones that
// `wasm/src/defined.rs::every_export_answers_the_snapshot_of_a_store_with_definitions`
// pins in `wasm/snapshots/defined.txt`: `claimed` is `claim(0.7, 0.4)`, whose
// link is its expanded term; `orphan` calls a body that the store does not
// hold, `misfit` calls `not` with a number, and `huge` calls `d4`, which
// costs more than the limit. A row priced by a call shows its value, the
// call by its word, and the explanation of the expanded term. A row whose
// call does not expand keeps the library's words for why, and has no
// explanation tree and no value. The page holds the words of the store.
const CLAIMED = {"body":{"delta":-1.0,"kind":"offset","term":{"kind":"conj","p":0.0,"terms":[{"body":{"delta":-1.0,"kind":"offset","term":{"kind":"flat","value":0.7}},"gate":{"kind":"flat","value":0.7},"kind":"gate"},{"body":{"delta":-1.0,"kind":"offset","term":{"body":{"delta":-1.0,"kind":"offset","term":{"kind":"flat","value":0.4}},"gate":{"kind":"flat","value":0.4},"kind":"gate"}},"gate":{"body":{"delta":-1.0,"kind":"offset","term":{"kind":"flat","value":0.4}},"gate":{"kind":"flat","value":0.4},"kind":"gate"},"kind":"gate"}]}},"gate":{"kind":"conj","p":0.0,"terms":[{"body":{"delta":-1.0,"kind":"offset","term":{"kind":"flat","value":0.7}},"gate":{"kind":"flat","value":0.7},"kind":"gate"},{"body":{"delta":-1.0,"kind":"offset","term":{"body":{"delta":-1.0,"kind":"offset","term":{"kind":"flat","value":0.4}},"gate":{"kind":"flat","value":0.4},"kind":"gate"}},"gate":{"body":{"delta":-1.0,"kind":"offset","term":{"kind":"flat","value":0.4}},"gate":{"kind":"flat","value":0.4},"kind":"gate"},"kind":"gate"}]},"kind":"gate"};
const CLAIM_VALUE = 0.6535898384862245;
const calls: Record<string, unknown> = {"claimed":{"args":[{"number":0.7},{"number":0.4}],"definition":"8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a","kind":"call"},"orphan":{"args":[{"term":{"kind":"flat","value":0.5}}],"definition":"ca09899d9e48342345c173ffc0920744dc8404323df6790fc71d42b64cec98c8","kind":"call"},"misfit":{"args":[{"number":0.5}],"definition":"1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67","kind":"call"},"huge":{"args":[{"term":{"kind":"flat","value":0.5}}],"definition":"13b2a3373698d0b7561b73f58ee08cde6368bc0c98e1704f3c4dbf8c5a71b197","kind":"call"}};
const why: Record<string, string> = {
  "orphan": "definition not held: ca09899d9e48342345c173ffc0920744dc8404323df6790fc71d42b64cec98c8",
  "misfit": "the call does not fit definition 1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67: argument 0 is not of sort term",
  "huge": "the call of definition 13b2a3373698d0b7561b73f58ee08cde6368bc0c98e1704f3c4dbf8c5a71b197 costs 196606 nodes, more than the limit"
};
const unexpanded = (todo: string) => ({
  kind: "linked",
  head: { standing: "unknown", nodes: [], calls: [{ text: why[todo] }] },
  knots: [],
});
// `waiter` calls `refer`, `Ref(todo=Arg(0, entity))`, with the entity
// `claimed`: its stored function holds no reference, and its row's `waits`
// names what the walk of the expansion reads, so the page shows a wait on
// `claimed`.
const REFER = "c".repeat(64);
const CLAIM = "8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a";
const definitions = [{ genesis: null, names: { claim: [CLAIM], refer: [REFER] } }];
const defined = standIn(
  { ...calls, waiter: { args: [{ entity: "claimed" }], definition: REFER, kind: "call" } },
  {
    claimed: CLAIMED,
    orphan: unexpanded("orphan"),
    misfit: unexpanded("misfit"),
    huge: unexpanded("huge"),
    waiter: CLAIMED,
  },
  [
    {
      ...row("claimed", CLAIM_VALUE, null),
      shown: "claim(0.7, 0.4)",
      calls: [{ definition: CLAIM, head: { kind: "name", word: "claim" }, names: ["claim"], text: "claim: 8d007a77…" }],
    },
    {
      ...row("waiter", CLAIM_VALUE, null),
      shown: "refer(claimed)",
      calls: [{ definition: REFER, head: { kind: "name", word: "refer" }, names: ["refer"], text: "refer: cccccccc…" }],
      waits: [{ store: null, entity: "claimed" }],
    },
    ...Object.entries(why).map(([todo, text]) => ({ ...row(todo, null, null), unlinked: text })),
  ],
  { value: CLAIM_VALUE, tree: { kind: "gate", value: CLAIM_VALUE } },
  definitions,
);
const { view: page, targets: refers } = read(defined, [], naive(AT), "claimed", "every", "[]", null);
const claimed = page.entries.find((entry) => entry.todo === "claimed");
check(claimed?.value === CLAIM_VALUE, "a call: the row shows its value");
check(
  (page.explain.claimed as { kind?: string } | undefined)?.kind === "gate",
  "a call: the page explains the expanded term",
);
check(page.marks.claimed?.values.every((v) => v === CLAIM_VALUE) === true, "a call: its value on the trace");
check(refers.claimed?.length === 0, "a call with numbers for arguments waits on no todo");
check(
  JSON.stringify(refers.waiter) === JSON.stringify([{ kind: "home", todo: "claimed" }]),
  "a call waits on the todo that an entity argument names",
);
check(claimed?.shown === "claim(0.7, 0.4)", "a call: the row keeps the call by its word");
check(JSON.stringify(page.definitions) === JSON.stringify(definitions), "the page holds the words of the store");
for (const [todo, text] of Object.entries(why)) {
  const shown = page.entries.find((entry) => entry.todo === todo);
  check(shown?.value === null && shown.unlinked === text, `${todo}: the row keeps the library's words`);
  check(page.explain[todo] === undefined, `${todo}: no explanation tree`);
  check(page.marks[todo]?.values.every((v) => v === null) === true, `${todo}: no value on the trace`);
}

// THE STANDING OF A ROW. A todo whose first event is after the instant
// does not exist yet, and is `later`, whatever its state; a todo that
// exists is `open` or `closed` by its state. A todo whose first event is at
// the instant exists (law 87). `read` gives each row the standing that
// `standing` gives it, and the list and the item page read only that.
const kinds: { todo: string; state: string; begun: string; want: string }[] = [
  { todo: "o", state: "open", begun: "2026-09-01T12:00:00", want: "open" },
  { todo: "now", state: "open", begun: AT, want: "open" },
  { todo: "done", state: "completed", begun: "2026-09-01T12:00:00", want: "closed" },
  { todo: "gone", state: "cancelled", begun: "2026-09-01T12:00:00", want: "closed" },
  { todo: "soon", state: "open", begun: "2026-09-27T12:00:01", want: "later" },
  { todo: "far", state: "completed", begun: "2099-01-04T09:00:00", want: "later" },
];
const stood = kinds.map(({ todo, state, begun }) => ({ ...row(todo, 0.5, null), state, begun }));
const { view: standings } = read(standIn({}, {}, stood), [], naive(AT), null, "focus", "[]", null);
for (const { todo, want } of kinds) {
  const entry = standings.entries.find((e) => e.todo === todo);
  check(entry?.standing === want, `${todo}: the row's standing is ${want} (${entry?.standing})`);
  const wire = stood.find((e) => e.todo === todo) as Entry;
  check(standingAt(wire, AT) === want, `${todo}: standing gives ${want}`);
}

if (failures.length > 0) throw new Error(`view: ${failures.length} checks failed`);
