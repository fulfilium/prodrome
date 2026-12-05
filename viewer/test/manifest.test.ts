// The manifest that `prodrome manifest` writes, read by the page's own reader.
//
// For each fixture store, `viewer/test/stores/<store>/index.json` is the file
// that the verb wrote (`make-stores.mjs` runs it, and then runs `verify`,
// which checks the file against `objects/`). The page's reader, `names` of
// `src/fetch.ts`, must list exactly the objects of the store, in the order of
// the file, and notice no entry that is not an object's name. SPEC law 141.
//
//   node manifest.test.mjs STORES

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { names } from "../src/fetch";

const stores = process.argv[2];
if (!stores) {
  console.error("usage: manifest.test.mjs STORES");
  process.exit(2);
}

let failures = 0;
const check = (ok: boolean, what: string) => {
  if (!ok) {
    failures++;
    console.error(`FAIL ${what}`);
  }
};

for (const store of readdirSync(stores, { withFileTypes: true }).filter((e) => e.isDirectory())) {
  const dir = join(stores, store.name);
  const held = readdirSync(join(dir, "objects"))
    .filter((file) => file.endsWith(".py"))
    .map((file) => file.slice(0, -3))
    .sort();
  const text = readFileSync(join(dir, "index.json"), "utf8");
  check(text.endsWith("]\n") && !text.slice(0, -1).includes("\n"), `${store.name}: one line and a newline`);
  const listing = names(JSON.parse(text), "index.json");
  check(listing.kind === "listed", `${store.name}: the reader lists the store`);
  if (listing.kind === "listed") {
    check(JSON.stringify(listing.names) === JSON.stringify(held), `${store.name}: the names are those of objects/`);
    check(listing.notes.length === 0, `${store.name}: no entry is noticed`);
  }
}

if (failures > 0) process.exit(1);
console.log("manifest: ok");
