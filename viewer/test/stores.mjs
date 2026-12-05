// A headless test of a page of several stores, in Chromium.
//
//   node viewer/test/stores.mjs APP STORES [SHOTS]
//
// APP is a build of the viewer that reads stores from this machine
// (`VIEWER_LOOPBACK=1 viewer/build.sh`), and STORES holds the stores `alpha`,
// `beta`, `gamma` and `delta` that `make-stores.mjs` makes
// (`viewer/test/stores/`).
// The test serves the app on one local origin and the stores on another,
// which sends `Access-Control-Allow-Origin: *` as GitHub's raw host does. The
// store host serves the `index.json` that `prodrome manifest` wrote in each
// of the four stores, and serves altered copies of `alpha`: a copy with the objects of `a2` left out, a copy
// whose `Created` of `a2` has one byte changed, a copy whose listing names an
// object it does not serve, the same store under a second address, and one
// address that holds both `alpha` and `gamma`, and two hosts that send a
// body with no end, and a host that refuses every request with HTTP 403.
// The app's host also serves, under `/site/`, a site whose own store is
// `gamma`, and under `/site-delta/`, a site whose own store is `delta`.
// SHOTS, if given, is a directory for pictures of the list and of an item.
// Needs Playwright, as smoke.mjs does; not part of `nix flake check`.
import { createServer } from "node:http";
import { readdir, readFile, stat } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const [app, stores, shots] = process.argv.slice(2);
if (!app || !stores) {
  console.error("usage: stores.mjs APP STORES");
  process.exit(2);
}

const TYPES = {
  ".html": "text/html", ".js": "text/javascript", ".css": "text/css",
  ".json": "application/json", ".wasm": "application/wasm", ".otf": "font/otf",
  ".py": "text/plain; charset=utf-8", ".md": "text/plain; charset=utf-8",
};

async function objectsOf(store) {
  const dir = join(stores, store, "objects");
  const names = (await readdir(dir)).filter((f) => f.endsWith(".py")).map((f) => f.slice(0, -3)).sort();
  return Promise.all(names.map(async (hash) => ({ hash, text: await readFile(join(dir, `${hash}.py`), "utf8") })));
}

/** The names that the store's own `index.json` lists: the file that `prodrome manifest` wrote. */
async function listedBy(store) {
  return JSON.parse(await readFile(join(stores, store, "index.json"), "utf8"));
}

const alpha = await objectsOf("alpha");
const beta = await objectsOf("beta");
const gamma = await objectsOf("gamma");
const delta = await objectsOf("delta");
const geneses = JSON.parse(await readFile(join(stores, "geneses.json"), "utf8"));
// This site's own store, for case 11: all of gamma, the issue's title in
// markup included. A copy less the two items that Typst itself refuses (an
// endless loop, and a read of `/data.json`) is `gamma-typst`, for case 8.
const siteStore = gamma;
const runnable = gamma.filter((o) => !/todo='g-(loop|read)'/.test(o.text));
const ofA2 = alpha.filter((o) => o.text.includes("todo='a2'"));
const createdA2 = ofA2.find((o) => o.text.includes("Created("));
const absent = "0".repeat(64);

/** Each path the store host serves: its objects, and what its listing names. */
const served = {
  alpha: { objects: alpha, listed: await listedBy("alpha") },
  beta: { objects: beta, listed: await listedBy("beta") },
  "alpha-copy": { objects: alpha, listed: alpha.map((o) => o.hash) },
  "alpha-part": { objects: alpha, listed: alpha.filter((o) => !ofA2.includes(o)).map((o) => o.hash) },
  "alpha-bad": {
    objects: alpha.map((o) => (o === createdA2 ? { ...o, text: o.text.replace("a2", "a3") } : o)),
    listed: alpha.map((o) => o.hash),
  },
  "alpha-gap": { objects: alpha, listed: [...alpha.map((o) => o.hash), absent] },
  gamma: { objects: gamma, listed: await listedBy("gamma") },
  "gamma-typst": { objects: runnable, listed: runnable.map((o) => o.hash) },
  "endless-object": { objects: alpha, listed: alpha.map((o) => o.hash), endless: "object" },
  "endless-index": { objects: alpha, listed: alpha.map((o) => o.hash), endless: "index" },
  "alpha-gamma": { objects: [...alpha, ...gamma], listed: [...alpha, ...gamma].map((o) => o.hash) },
  delta: { objects: delta, listed: await listedBy("delta") },
  refused: { objects: [], listed: [], refuses: true },
};

/** The sites that the app's host serves, each with its own store beside the app. */
const sites = { site: siteStore, "site-delta": delta };

const requests = { app: [], stores: [] };
const storeServer = createServer((req, res) => {
  requests.stores.push(req.url);
  const headers = { "access-control-allow-origin": "*" };
  const [, store, ...rest] = decodeURIComponent(new URL(req.url, "http://x").pathname).split("/");
  const at = served[store];
  if (at === undefined) return res.writeHead(404, headers).end();
  if (at.refuses) return res.writeHead(403, headers).end();
  const path = rest.join("/");
  const object = /^objects\/([0-9a-f]{64})\.py$/.exec(path);
  // A body with no end and no stated length: for the listing, or for the
  // first object of the listing.
  if ((at.endless === "index" && path === "index.json") || (at.endless === "object" && object?.[1] === at.listed[0])) {
    res.writeHead(200, { ...headers, "content-type": TYPES[".py"] });
    const chunk = Buffer.alloc(1 << 16, 0x20);
    const more = () => {
      if (res.destroyed) return;
      res.write(chunk, () => setImmediate(more));
    };
    res.on("close", () => res.destroy());
    return more();
  }
  if (path === "index.json") {
    return res.writeHead(200, { ...headers, "content-type": TYPES[".json"] }).end(JSON.stringify(at.listed));
  }
  const found = object && at.objects.find((o) => o.hash === object[1]);
  if (!found) return res.writeHead(404, headers).end();
  res.writeHead(200, { ...headers, "content-type": TYPES[".py"] }).end(found.text);
});

const appServer = createServer(async (req, res) => {
  requests.app.push(req.url);
  let path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  const site = Object.entries(sites).find(([prefix]) => path.startsWith(`/${prefix}/`));
  if (site !== undefined) {
    const [prefix, own] = site;
    path = path.slice(prefix.length + 1);
    if (path === "/index.json") return res.writeHead(200, { "content-type": TYPES[".json"] }).end(JSON.stringify(own.map((o) => o.hash)));
    const object = /^\/objects\/([0-9a-f]{64})\.py$/.exec(path);
    const found = object && own.find((o) => o.hash === object[1]);
    if (object) return found ? res.writeHead(200, { "content-type": TYPES[".py"] }).end(found.text) : res.writeHead(404).end();
  }
  let file = normalize(join(app, path));
  try {
    if ((await stat(file)).isDirectory()) file = join(file, "index.html");
    res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
    res.end(await readFile(file));
  } catch {
    res.writeHead(404).end();
  }
});

await new Promise((ok) => storeServer.listen(0, "127.0.0.1", ok));
await new Promise((ok) => appServer.listen(0, "127.0.0.1", ok));
const host = `http://127.0.0.1:${storeServer.address().port}`;
const base = `http://127.0.0.1:${appServer.address().port}/`;
const at = (store) => `${host}/${store}/`;

const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures.push(what);
};

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? undefined });
const WIDTH = 420;
const page = await browser.newPage({ viewport: { width: WIDTH, height: 900 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
// The browser logs the one 404 that case 5 asks for, and the 403s of the
// host that refuses (case 17); every other error fails.
const asked = `/alpha-gap/objects/${"0".repeat(64)}.py`;
const expected = (url) => url.endsWith(asked) || url.includes("/refused/");
page.on("console", (m) => m.type() === "error" && !expected(m.location().url) && errors.push(m.text()));

/** Open a fragment in a fresh load, and wait for Typst. */
async function open(fragment) {
  await page.goto("about:blank");
  await page.goto(`${base}${fragment}`);
  await page.waitForSelector('body[data-state="typeset"]', { timeout: 120_000 });
}

/** Each row of the list: its own link's text and href, its price, and its waits. */
const rows = () =>
  page.locator(".roadmap tbody tr").evaluateAll((trs) =>
    trs.map((tr) => {
      const own = [...tr.querySelectorAll("a")].find((a) => a.closest(".waits") === null);
      return {
        key: own?.textContent ?? "",
        href: own?.getAttribute("href") ?? "",
        price: tr.querySelector(".price")?.textContent?.trim() ?? "",
        waits: tr.querySelector(".waits")?.textContent?.replace(/\s+/g, " ").trim() ?? "",
        waitHref: tr.querySelector(".waits a")?.getAttribute("href") ?? null,
      };
    }),
  );
const notices = () => page.locator("#notices").evaluate((el) => (el.hidden ? "" : el.textContent.replace(/\s+/g, " ")));

// 1. Two stores, a wait from one to the other: one list, linked.
const two = `?alpha=${at("alpha")}&beta=${at("beta")}`;
let start = Date.now();
await open(`#/${two}`);
let list = await rows();
// b1 and a1 are both 40%, and the core breaks the tie by genesis.
const tied = geneses.alpha < geneses.beta ? ["alpha/a1", "beta/b1"] : ["beta/b1", "alpha/a1"];
check(
  JSON.stringify(list.map((r) => r.key)) === JSON.stringify([...tied, "beta/b2", "alpha/a2"]),
  `one list of both stores in the core's order (${list.map((r) => `${r.key} ${r.price}`).join(", ")}; ${Date.now() - start} ms)`,
);
const b1 = list.find((r) => r.key === "beta/b1");
check(b1?.price.includes("40%"), `beta/b1 is priced by alpha/a1, which it waits on (${b1?.price})`);
check(b1?.waits === "waits on alpha/a1", `beta/b1 says it waits on alpha/a1 (${b1?.waits})`);
check(b1?.waitHref === `#/todo/alpha/a1${two}`, "the wait links to alpha/a1, and the link keeps the stores");
check(list.every((r) => r.href.endsWith(two)), "every row's link keeps the stores");
check((await notices()) === "", "nothing is left out of either store");
check((await page.locator("#stores a").allTextContents()).join(",") === "All stores,alpha,beta", "the page links each store's own list");
check((await page.evaluate(() => document.documentElement.scrollWidth)) <= WIDTH, `the list does not scroll sideways at ${WIDTH}px`);
if (shots) await page.screenshot({ path: `${shots}/stores-list.png`, fullPage: true });

await page.goto(`${base}#/in/beta${two}`);
await page.waitForFunction(() => document.querySelectorAll(".roadmap tbody tr").length === 2, null, { timeout: 60_000 });
check(
  JSON.stringify((await rows()).map((r) => r.key)) === JSON.stringify(["beta/b1", "beta/b2"]),
  "the list of one store keeps that store's rows",
);

await page.goto(`${base}#/todo/alpha/a1${two}`);
await page.waitForFunction(() => document.title.startsWith("alpha/a1"), null, { timeout: 60_000 });
await page.waitForSelector('body[data-state="typeset"]');
const waitedBy = await page.locator(".typst .waits").allTextContents();
check(waitedBy.some((t) => t.replace(/\s+/g, " ").includes("Waited on by beta/b1")), `alpha/a1's page names beta/b1 (${waitedBy.join(" | ")})`);
check((await page.locator(".marks svg").count()) === 1, "alpha/a1's page draws its thirty days");
if (shots) await page.screenshot({ path: `${shots}/stores-item.png`, fullPage: true });
const objectLinks = await page.locator(".history a").evaluateAll((as) => as.map((a) => a.getAttribute("href")));
check(objectLinks.length > 0 && objectLinks.every((h) => h.startsWith(`${at("alpha")}objects/`)), "the history links objects on alpha's own host");

// 2. The same wait with the other store not loaded.
await open(`#/?beta=${at("beta")}`);
list = await rows();
const alone = list.find((r) => r.key === "b1");
check(alone?.price.includes("unpriced") || alone?.price === "", `b1 alone reads ∅ (${alone?.price})`);
check(/^waits on [0-9a-f]{12}…\/a1, in a store not loaded$/.test(alone?.waits ?? ""), `b1 alone says its store is not loaded (${alone?.waits})`);

// 3. Two addresses of one store, one a partial copy: one store, the union of both.
await open(`#/?${at("alpha-part")}&${at("alpha-copy")}`);
list = await rows();
check(JSON.stringify(list.map((r) => r.key)) === JSON.stringify(["a1", "a2"]), `two addresses of one store are one store, holding both copies' objects (${list.map((r) => r.key)})`);
let said = await notices();
check(said.includes("2 addresses hold the same prodrome") && said.includes("come only from"), `the page says it joined two addresses, and what only one holds: ${said}`);
let bar = await page.locator("#stores").textContent();
check(bar.includes("not this site's store") && bar.includes(at("alpha-part")) && bar.includes(at("alpha-copy")), `the page names both addresses, whole: ${bar}`);

// 4. One object's bytes changed: refused, the rest shown, the page says which.
await open(`#/?${at("alpha-bad")}`);
list = await rows();
check(JSON.stringify(list.map((r) => r.key)) === JSON.stringify(["a1"]), `a1 is shown and a2, which rests on the changed object, is not (${list.map((r) => r.key)})`);
said = await notices();
check(said.includes(createdA2.hash.slice(0, 12)) && said.includes("does not hash to its own name"), `the page names the changed object: ${said}`);

// 5. A listing that names an object the host does not serve.
await open(`#/?${at("alpha-gap")}`);
said = await notices();
check(said.includes(`${absent.slice(0, 12)}, which the page did not get: HTTP 404`), `the page names the object the host does not serve: ${said}`);
check((await rows()).length === 2, "the store's items are shown");
if (shots) await page.screenshot({ path: `${shots}/stores-gap.png`, fullPage: true });

// 6. A link that pins a genesis the store does not hold.
await open(`#/?alpha=${at("alpha")}!${"e".repeat(64)}&beta=${at("beta")}`);
said = await notices();
check(said.includes("the link expects the genesis eeeeeeeeeeee"), `a pinned genesis that is not there refuses the store: ${said}`);
check(JSON.stringify((await rows()).map((r) => r.key)) === JSON.stringify(["b2", "b1"]), "the other store is shown");

// 7. An address that is not one.
await open(`#/?ftp://example.org/s/&beta=${at("beta")}`);
check((await notices()).includes("not a store's address"), "an address that is not one is refused, by its text");

// 8. A store's text crafted to attack the page is shown as written, and never run.
/** What a page's typeset part holds that it must not: styles, positioned layers, names, and a clobbered DOM. */
const attacks = () =>
  page.evaluate(() => ({
    styles: document.querySelectorAll("#page style").length,
    styled: [...document.querySelectorAll("#page [style]")].filter((el) => el.namespaceURI !== "http://www.w3.org/2000/svg").length,
    named: document.querySelectorAll("#page [name], #page [id=createElement]").length,
    dom: typeof document.createElement,
    notices: !document.getElementById("notices").hidden || document.getElementById("notices").childElementCount === 0,
    text: document.getElementById("page").textContent,
  }));
// `gamma-typst` holds no item that Typst refuses, so only the rule keeps its
// text from being run; `gamma` holds the endless loop too.
await open(`#/?gamma=${at("gamma-typst")}&alpha=${at("alpha")}`);
let seen = await attacks();
check(seen.styles === 0 && seen.styled === 0 && seen.named === 0 && seen.dom === "function", `a foreign store's crafted text adds no style, layer or name (${JSON.stringify({ ...seen, text: undefined })})`);
check(seen.text.includes('#html.elem("style"'), "a foreign store's text is shown as written");
check(await page.locator("#stores").isVisible(), "the page names where each store comes from");
await open(`#/?gamma=${at("gamma")}`);
check((await attacks()).text.includes("#while true {}"), "an endless loop in a foreign store's text is shown, and the page is typeset");

// 9. One address that holds two prodromes, each with an item a1: two rows.
await open(`#/?x=${at("alpha-gamma")}`);
list = await rows();
const a1s = list.map((r) => r.key).filter((k) => k.endsWith("/a1")).sort();
const parts = [`x-${geneses.alpha.slice(0, 8)}/a1`, `x-${geneses.gamma.slice(0, 8)}/a1`].sort();
check(JSON.stringify(a1s) === JSON.stringify(parts), `two prodromes of one address with one id show two rows (${a1s})`);

// 10. Three addresses, the third holding both of the first two: one store, said so.
await open(`#/?${at("alpha")}&${at("gamma")}&${at("alpha-gamma")}`);
said = await notices();
check(said.includes("3 addresses hold the same prodrome"), `the page joins all three addresses, and says so: ${said}`);
check(JSON.stringify((await rows()).map((r) => r.key).filter((k) => k.endsWith("/a1")).sort()) === JSON.stringify(parts.map((p) => p.replace(/^x-/, "alpha-"))), "and shows both a1 rows under the first address's label");

// 11. This site's own store is shown as written too: an issue's title, which
// anyone may write, is in it, and no store says yet who may write markup.
await page.goto("about:blank");
await page.goto(`${base}site/#/`);
await page.waitForSelector('body[data-state="typeset"]', { timeout: 120_000 });
seen = await attacks();
check(seen.styles === 0 && seen.styled === 0 && seen.named === 0 && seen.dom === "function", `this site's own crafted text adds no style, layer or name (${JSON.stringify({ ...seen, text: undefined })})`);
check(seen.text.includes('*Mirrored* #html.elem("style"') && seen.text.includes("#while true {}"), "this site's own text, an issue's title included, is shown as written");

// 12. A host that sends a body with no end: the page stops at its bound and says so.
await open(`#/?${at("endless-object")}&${at("endless-index")}`);
said = await notices();
check(said.includes("larger than 1048576 bytes, the page's bound"), `an endless object is cut at its bound: ${said}`);
check(said.includes("index.json is larger than 16777216 bytes"), `an endless listing is cut at its bound: ${said}`);

// 13. The cache of checked objects counts what it holds.
await open(`#/?${at("beta")}`);
await page.waitForFunction(
  async () => {
    const hit = await (await caches.open("prodrome-checked")).match(new URL("prodrome-checked-tally", location.href).href);
    return hit !== undefined && (await hit.json()).objects > 0;
  },
  null,
  { timeout: 30_000, polling: 200 },
);
check(true, "the cache of checked objects keeps its tally");

// 14. The sanitiser, case by case (test/sanitise.test.ts, in a build for tests).
await page.goto("about:blank");
await page.addScriptTag({ content: await readFile(join(app, "sanitise-test.js"), "utf8") });
const sanitised = await page.evaluate(() => window.sanitised);
check(sanitised.failed.length === 0, `the sanitiser holds in ${sanitised.cases} cases${sanitised.failed.length ? ": " + sanitised.failed.join(" | ") : ""}`);
check(await page.locator("#stores").isHidden(), "a page of this site's own store needs no list of stores");

// 15. A store written as content records alone: each item of `delta` is an
// `Authored` record with its spec, and no item has a `Created`. Law 87: the
// list shows the open items in the core's price order, alone and merged with
// another store. The item `d-later` has a record dated in 2099, so it does
// not exist yet: neither list shows it, and its page says when it begins.
/** The todo ids that a store's objects name. */
const idsOf = (objects) => [...new Set(objects.flatMap((o) => /todo='([^']+)'/.exec(o.text)?.[1] ?? []))].sort();
const deltaIds = idsOf(delta);
/** The keys of the rows of the "Closed" list: each item link outside the table of open items. */
const closedKeys = () =>
  page.locator("#page a[href^='#/todo/']").evaluateAll((as) => as.filter((a) => a.closest(".roadmap") === null).map((a) => a.textContent));
await open(`#/?delta=${at("delta")}`);
list = await rows();
const deltaOpen = [["d-errors", "25%"], ["d-parser", "55%"], ["d-port", "60%"], ["d-figures", "70%"]];
check(
  list.length === deltaOpen.length && deltaOpen.every(([key, price], i) => list[i].key === key && list[i].price.includes(price)),
  `a store of content records alone lists its open items by price (${list.map((r) => `${r.key} ${r.price}`).join(", ")})`,
);
check((await page.locator("#page").textContent()).includes("4 open on"), "the list says 4 open");
const closed = await closedKeys();
check(JSON.stringify(closed) === JSON.stringify(["d-format", "d-release"]), `the closed list holds the cancelled and the completed item (${closed})`);
check(
  JSON.stringify([...list.map((r) => r.key), ...closed, "d-later"].sort()) === JSON.stringify(deltaIds),
  `the open and closed items, and d-later, are every item of the store (${deltaIds})`,
);
check((await notices()) === "", "nothing of delta is left out");

// 16. THE LIST AND THE ITEM PAGE READ ONE STANDING (view.ts's `standing`).
// Over each store of the fixtures alone: the list's open items are exactly
// the items whose own page says "open"; the closed list holds exactly the
// items whose page gives another state; and every other item's page says
// when the item begins.
/** What the page of an item says of its standing: `open`, `closed`, or `later`, from its facts. */
async function standingOnPage(store, id) {
  await page.evaluate(() => (document.body.dataset.state = "loading"));
  await page.goto(`${base}#/todo/${id}?${store}=${at(store)}`);
  await page.waitForFunction((id) => document.title === `${id} — Prodrome`, id, { timeout: 60_000 });
  await page.waitForSelector('body[data-state="typeset"]');
  const facts = (await page.locator(".facts").textContent()).replace(/\s+/g, " ");
  if (/\bbegins\b/.test(facts)) return "later";
  if (/\bopen\b/.test(facts)) return "open";
  return /\b(completed|cancelled)\b/.test(facts) ? "closed" : `none (${facts})`;
}
const sameSet = (a, b) => JSON.stringify([...a].sort()) === JSON.stringify([...b].sort());
for (const [store, objects] of Object.entries({ alpha, beta, gamma, delta })) {
  await open(`#/?${store}=${at(store)}`);
  const openKeys = (await rows()).map((r) => r.key);
  const closedList = await closedKeys();
  const onPage = {};
  for (const id of idsOf(objects)) onPage[id] = await standingOnPage(store, id);
  const which = (kind) => Object.keys(onPage).filter((id) => onPage[id] === kind);
  check(sameSet(openKeys, which("open")), `${store}: the list's open items (${openKeys}) are the items whose page says open (${which("open")})`);
  check(sameSet(closedList, which("closed")), `${store}: the closed list (${closedList}) holds the items whose page says closed (${which("closed")})`);
  check(
    sameSet([...openKeys, ...closedList, ...which("later")], Object.keys(onPage)),
    `${store}: every other item's page says when it begins (${which("later")})`,
  );
}
await page.goto(`${base}#/todo/d-later?delta=${at("delta")}`);
await page.waitForFunction(() => document.title.startsWith("d-later"), null, { timeout: 60_000 });
await page.waitForSelector('body[data-state="typeset"]');
const facts = (await page.locator(".facts").textContent()).replace(/\s+/g, " ");
check(facts.includes("begins Jan 4, 2099"), `the page of d-later says when it begins (${facts})`);
await page.goto(`${base}#/todo/d-parser?delta=${at("delta")}`);
await page.waitForFunction(() => document.title.startsWith("d-parser"), null, { timeout: 60_000 });
await page.waitForSelector('body[data-state="typeset"]');
const parser = (await page.locator("#page").textContent()).replace(/\s+/g, " ");
check(parser.includes("Write the parser") && parser.includes("55% now, flat"), `the page of d-parser reads its text and its price (${parser.slice(0, 160)})`);
if (shots) await page.screenshot({ path: `${shots}/stores-delta-item.png`, fullPage: true });
await open(`#/?alpha=${at("alpha")}&delta=${at("delta")}`);
list = await rows();
const merged = ["delta/d-errors", "alpha/a1", "delta/d-parser", "delta/d-port", "delta/d-figures", "alpha/a2"];
check(JSON.stringify(list.map((r) => r.key)) === JSON.stringify(merged), `merged with alpha, delta's open items keep the core's price order (${list.map((r) => `${r.key} ${r.price}`).join(", ")})`);
check(JSON.stringify(await closedKeys()) === JSON.stringify(["delta/d-format", "delta/d-release"]), "merged with alpha, delta's closed items are listed");
if (shots) await page.screenshot({ path: `${shots}/stores-delta.png`, fullPage: true });

// 17. An address with one store: its rows in the core's order, keyed by
// their ids, and nothing left out.
await open(`#/?alpha=${at("alpha")}`);
list = await rows();
check(
  JSON.stringify(list.map((r) => `${r.key} ${r.price}`)) === JSON.stringify(["a1 40%", "a2 80%"]),
  `one store's items are listed by price, keyed by their ids (${list.map((r) => `${r.key} ${r.price}`).join(", ")})`,
);
check((await notices()) === "", "nothing of alpha is left out");
bar = await page.locator("#stores").textContent();
check(bar.includes("alpha (not this site's store), from") && bar.includes(at("alpha")), `the page names the one store and its address: ${bar}`);

// 18. A host that refuses: its store is a notice, and the other store is shown.
await open(`#/?${at("refused")}&beta=${at("beta")}`);
said = await notices();
check(said.includes("HTTP 403"), `the page says that the host refused: ${said}`);
check(JSON.stringify((await rows()).map((r) => r.key)) === JSON.stringify(["b2", "b1"]), "the store whose host answers is shown");

// 19. THE SITE'S OWN STORE: a page with no store in its address lists the
// store beside the app as case 15 lists `delta` from a link: the same rows
// in the same order, keyed by their ids.
await page.goto("about:blank");
await page.goto(`${base}site-delta/#/`);
await page.waitForSelector('body[data-state="typeset"]', { timeout: 120_000 });
list = await rows();
check(
  list.length === deltaOpen.length && deltaOpen.every(([key, price], i) => list[i].key === key && list[i].price.includes(price) && list[i].href === `#/todo/${key}`),
  `the site's own store lists its open items by price (${list.map((r) => `${r.key} ${r.price}`).join(", ")})`,
);
check(JSON.stringify(await closedKeys()) === JSON.stringify(["d-format", "d-release"]), "the site's own store lists its closed items");
check(await page.locator("#stores").isHidden(), "a page of the site's own store names no stores");
check((await notices()) === "", "nothing of the site's own store is left out");

// THE ADDRESSES REACH NO HOST BUT THE STORES': the app's host is asked
// only for the app's files, and no request carries a store's address.
const leaked = requests.app.filter((url) => !url.startsWith("/site-delta/") && /alpha|beta|gamma|delta|127\.0\.0\.1/.test(url));
check(leaked.length === 0, `the viewer's host never sees a store's address (${requests.app.length} requests)`);
check(requests.stores.every((url) => /^\/[a-z-]+\/(index\.json|objects\/[0-9a-f]{64}\.py)$/.test(url)), "the store host is asked only for listings and objects");

check(errors.length === 0, `no page errors${errors.length ? ": " + errors.join(" | ") : ""}`);
await browser.close();
appServer.close();
storeServer.close();
if (failures.length) {
  console.error(`${failures.length} failed`);
  process.exit(1);
}
