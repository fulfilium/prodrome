// SEVERAL STORES, ONE LIST. This file turns the objects that the page
// fetched from each address into the data that one page typesets. It makes
// no decision of its own: the core compiled to WebAssembly makes each one in
// one call, `Todos.join` (SPEC §6.8). The core
//
// 1. checks each address's objects: it leaves out every object whose bytes
//    do not hash to its name, every object that does not parse, and
//    everything that rests on one of them (SPEC §3, law 40), and it refuses
//    an address that does not hold the genesis that the link pins;
// 2. groups the addresses that share a prodrome into one store, and splits
//    a store of several prodromes into one part for each;
// 3. reads every part together, in the one list order of SPEC §6.7, with
//    each row's key, its store and its waits: a row of the list, a todo that
//    a loaded store does not hold, or a store that the list does not hold;
// 4. words what the page says about each address and store.
//
// This file adds the fetch's own findings, the part of each item's page that
// `read` gives (view.ts), and the links. A failure of one address is a
// notice, and the other addresses are shown.

import { baseOf, labels, printAddress, type Address, type Pin, type Route } from "./address";
import type { Fetched, Lister, Listing } from "./fetch";
import { read, standing, type Core, type Entry, type Item, type ObjectIn, type View } from "./view";
import { iso, type Naive } from "./time";

/** One address of a store, as the page loads it. The site's own store has no address. */
export interface Source {
  label: string;
  /** The URL under which the store's `objects/` lies, with its `/`. */
  base: string;
  pin: Pin;
  /** Where the names of the store's objects come from: the site, or a link. */
  lister: Lister;
  /** The address as the link wrote it, or words for the site's own store. */
  shown: string;
}

/** The site's own store, which a page with no store in its address shows. */
export const SITE: Source = {
  label: "roadmap",
  base: "",
  pin: { kind: "any" },
  lister: { kind: "site" },
  shown: "this site's store",
};

/** What the page tells a reader about one address or store. */
export interface Notice {
  label: string;
  shown: string;
  lines: string[];
}

/** One address as the page fetched it: its listing, and each object the listing names. */
export interface Loaded {
  source: Source;
  listing: Listing;
  fetched: Fetched[];
}

/** A store as the bar above the page names it: its label, its addresses, and whether this site serves it. */
export interface Shelf {
  label: string;
  addresses: string[];
  from: Lister["kind"];
}

/**
 * Another item that an item waits on, or that waits on it: one the page
 * shows, one of a store the page has not loaded, or one that a loaded store
 * does not hold. The core prices the last two as `∅` (SPEC §7.2).
 */
export type Wait =
  | { kind: "loaded"; label: string; href: string }
  | { kind: "elsewhere"; label: string }
  | { kind: "unheld"; label: string };

/**
 * An §6.7 row as a page shows it: its key in the page, its store, its
 * standing, and its waits, each linked where the page shows it.
 */
export interface Shown extends Omit<Item, "waits"> {
  key: string;
  store: string;
  waits: Wait[];
  waitedBy: Wait[];
}

/** What `typst/lib.typ` reads for a page of one or several stores; see typst/README.md. */
export interface Page extends Omit<View, "entries"> {
  entries: Shown[];
  /** The labels of the stores shown, in the link's order. */
  stores: string[];
  /** What follows `#/todo/<key>` in a link to an item: the stores' part of the address. */
  query: string;
  /** Where the history of the focused item links an object's file. */
  objects: string;
  title: string;
}

/** A wait as `Todos.join` answers it. */
type Joined = { kind: "loaded"; key: string } | { kind: "elsewhere"; label: string } | { kind: "unheld"; label: string };

/** A row of `Todos.join`: a row of `entries`, with its key, its store and its waits resolved. */
interface Row extends Omit<Entry, "waits"> {
  key: string;
  store: string;
  waits: Joined[];
  waitedBy: Joined[];
}

/** One prodrome that the list shows: its label, its genesis (`null` for a legacy chain), its store's addresses, its objects. */
interface Part {
  label: string;
  genesis: string | null;
  addresses: string[];
  objects: string[];
}

/** The answer of `Todos.join`. */
interface Answer {
  at: string;
  entries: Row[];
  parts: Part[];
  addresses: { label: string; kept: string[] | null }[];
  notices: { label: string; addresses: string[]; lines: string[] }[];
  prices: unknown[];
}

/** A core answer, or the text of its refusal. */
function attempt<T>(run: () => T): { kind: "ok"; value: T } | { kind: "failed"; why: string } {
  try {
    return { kind: "ok", value: run() };
  } catch (error) {
    return { kind: "failed", why: error instanceof Error ? error.message : String(error) };
  }
}

/** The page's link to an item: its key, and the stores' part of the address. */
export function hrefOf(key: string, query: string): string {
  return `#/todo/${key}${query}`;
}

/** What the fetch of one address found: why its listing failed, or each object that the host did not serve. */
function fetchLines({ listing, fetched }: Loaded): string[] {
  if (listing.kind === "failed") return [listing.why];
  const missing = fetched.flatMap((f) => (f.kind === "missing" ? [`the listing names ${f.hash.slice(0, 12)}, which the page did not get: ${f.why}`] : []));
  return [...listing.notes, ...missing];
}

/**
 * The data of one page of the stores, read at `now`: every row of every
 * store, in the core's one list order. `route` says which item the page is
 * about, if any. `kept` gives, for each address, the objects that the core
 * kept, which the page may cache.
 */
export function readStores(
  core: Core,
  loaded: Loaded[],
  now: Naive,
  route: Route,
  query: string,
): { page: Page; notices: Notice[]; shelves: Shelf[]; kept: { source: Source; objects: ObjectIn[] }[] } {
  const at = iso(now);
  const byLabel = new Map(loaded.map((one) => [one.source.label, one]));
  const shownOf = (labels: string[]) => labels.map((label) => byLabel.get(label)?.source.shown ?? label).join(", ");
  const sent = loaded.filter((one) => one.listing.kind === "listed");
  const addresses = sent.map(({ source, fetched }) => ({
    label: source.label,
    pin: source.pin.kind === "genesis" ? source.pin.genesis : null,
    objects: fetched.flatMap((f) => (f.kind === "held" ? [f.object] : [])),
  }));
  const objects = new Map(addresses.flatMap((a) => a.objects.map((o) => [o.hash, o] as const)));

  const fetchNotices = new Map(loaded.map((one) => [one.source.label, fetchLines(one)]));
  const answer = attempt(() => JSON.parse(core.Todos.join(JSON.stringify(addresses), at, "[]")) as Answer);
  const joined: Answer =
    answer.kind === "ok" ? answer.value : { at, entries: [], parts: [], addresses: [], notices: [], prices: [] };
  const notices: Notice[] = [];
  for (const notice of joined.notices) {
    const own = notice.addresses.length === 1 ? (fetchNotices.get(notice.addresses[0]) ?? []) : [];
    if (own.length > 0) fetchNotices.delete(notice.addresses[0]);
    notices.push({ label: notice.label, shown: shownOf(notice.addresses), lines: [...own, ...notice.lines] });
  }
  for (const [label, lines] of fetchNotices) {
    if (lines.length > 0) notices.unshift({ label, shown: shownOf([label]), lines });
  }
  if (answer.kind === "failed") notices.push({ label: "stores", shown: query, lines: [`the core could not read the stores together: ${answer.why}`] });

  // The part of the item the page is about: the one the route names, or the
  // part of the first row, in the core's order, that holds the todo.
  const focus = route.page === "item" ? route : null;
  const focusRow =
    focus === null
      ? undefined
      : joined.entries.find((row) => row.todo === focus.todo && (focus.within.kind === "every" || row.store === focus.within.label));
  const several = joined.parts.length > 1;
  const site = loaded.every((one) => one.source.lister.kind === "site");
  const link = (wait: Joined): Wait => (wait.kind === "loaded" ? { kind: "loaded", label: wait.key, href: hrefOf(wait.key, query) } : wait);

  const page: Page = {
    at: joined.at,
    entries: joined.entries.map((row) => ({ ...row, standing: standing(row, joined.at), waits: row.waits.map(link), waitedBy: row.waitedBy.map(link) })),
    order: joined.entries.map((row) => row.key),
    records: {},
    created: {},
    definitions: [],
    marks: {},
    explain: {},
    history: {},
    focus: focus === null ? null : (focusRow?.key ?? focus.todo),
    stores: joined.parts.map((part) => part.label),
    query,
    objects: "objects/",
    title: several ? "Stores" : site ? "Roadmap" : (joined.parts[0]?.label ?? "Stores"),
  };

  // Each part's records, texts, histories and curves, read on its own (view.ts).
  const prices = JSON.stringify(joined.prices);
  for (const part of joined.parts) {
    const keys = new Map(joined.entries.filter((row) => row.store === part.label).map((row) => [row.todo, row.key]));
    const own = focusRow?.store === part.label ? focusRow.todo : null;
    const held = part.objects.flatMap((name) => objects.get(name) ?? []);
    const reading = attempt(() => read(core, held, now, own, "focus", prices, part.genesis));
    if (reading.kind === "failed") {
      notices.push({ label: part.label, shown: shownOf(part.addresses), lines: [`the core could not read this store: ${reading.why}`] });
      continue;
    }
    const view = reading.value;
    if (own !== null) page.objects = `${byLabel.get(part.addresses[0])?.source.base ?? ""}objects/`;
    Object.assign(page.records, view.records);
    page.definitions.push(...view.definitions);
    const each = <T>(from: Record<string, T>, into: Record<string, T>) => {
      for (const [todo, value] of Object.entries(from)) {
        const key = keys.get(todo);
        if (key !== undefined) into[key] = value;
      }
    };
    each(view.created, page.created);
    each(view.marks, page.marks);
    each(view.explain, page.explain);
    each(view.history, page.history);
  }

  const shelves = joined.parts.map((part) => ({
    label: part.label,
    addresses: part.addresses.map((label) => byLabel.get(label)?.source.shown ?? label),
    from: part.addresses.every((label) => byLabel.get(label)?.source.lister.kind === "site") ? ("site" as const) : ("where" as const),
  }));
  const kept = joined.addresses.flatMap(({ label, kept }) => {
    const source = byLabel.get(label)?.source;
    return source === undefined || kept === null ? [] : [{ source, objects: kept.flatMap((name) => objects.get(name) ?? []) }];
  });
  return { page, notices, shelves, kept };
}

/** The sources a fragment's addresses name, each with its label, in order. */
export function sources(addresses: Address[]): Source[] {
  const names = labels(addresses);
  return addresses.map((address, at) => ({
    label: names[at],
    base: baseOf(address.where),
    pin: address.pin,
    lister: { kind: "where", where: address.where },
    shown: printAddress(address),
  }));
}
