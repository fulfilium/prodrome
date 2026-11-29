// The page of a todo on a loop, and of a todo that does not link, typesets:
// `read` gives an explanation tree only where the link of the todo holds a
// term at the page's instant, because `typst/lib.typ`'s `explanation` reads a
// tree's `kind`, and a standing has none. The core here is a stand-in that
// answers as prodrome-wasm does for three todos of one legacy store:
//
// - `a = Ref(a)`, on a loop at every instant;
// - `b = Ref(ghost)`, which does not link, because no event names `ghost`;
// - `c = Flat(0.5)`, a closed term.
//
// The answers of `link_node` and `explain` are the ones that
// `wasm/src/reference.rs::a_node_links_to_the_json_of_its_standings` pins.
// `viewer/build.sh` bundles this file with esbuild and runs it with node, so
// `nix build .#prodrome-viewer` fails when it fails.

import { read, treeOf, type Core, type ExplainAnswer } from "../src/view";
import { naive } from "../src/time";

const flat = { kind: "flat", value: 0.5 };
const links: Record<string, unknown> = {
  a: { kind: "linked", head: { standing: "loop" }, knots: [] },
  b: { kind: "linked", head: { standing: "unknown", nodes: ["ghost"] }, knots: [] },
  c: flat,
};

/** The standing of a link's JSON: its head, or `term` for a closed term. */
function standing(term: string): "loop" | "unknown" | "term" {
  const parsed = JSON.parse(term) as { kind: string; head?: { standing: "loop" | "unknown" } };
  return parsed.kind === "linked" && parsed.head !== undefined ? parsed.head.standing : "term";
}

const core: Core = {
  Todos: class {
    constructor() {
      throw new Error("not used");
    }
  } as unknown as Core["Todos"],
  entries: () =>
    JSON.stringify({
      at: "2026-09-27T12:00:00",
      entries: [],
      order: [],
      records: {},
      created: {},
    }),
  fold: () =>
    JSON.stringify({
      env: {},
      functions: {
        a: { kind: "ref", todo: "a" },
        b: { kind: "ref", todo: "ghost" },
        c: flat,
      },
      history: {},
      stream: {},
    }),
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

const failures: string[] = [];
const check = (ok: boolean, what: string) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures.push(what);
};

const { view } = read(core, [], naive("2026-09-27T12:00:00"), null, "every", "[]", null);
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

if (failures.length > 0) throw new Error(`view: ${failures.length} checks failed`);
