// Asks the module `again.wasm` twice under node, as `prodrome-again` does:
//
//   node again.mjs GLUE WASM FILE INSTANT
//
// The second answer goes to standard output. Standard error holds the
// milliseconds of each question, from the text of its prints to the answer of
// the module.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { haskell } from "./haskell.mjs";

const [glue, wasm, file, at] = process.argv.slice(2);
const { asked } = await haskell(await import(pathToFileURL(resolve(glue))), readFileSync(wasm));
const prints = readFileSync(file, "utf8").trimEnd().split("\n");
const next = prints.pop();
const start = performance.now();
asked(at, prints.join("\n"));
const between = performance.now();
const answer = asked(at, next);
const end = performance.now();
process.stdout.write(answer);
process.stderr.write(`${between - start} ${end - between}\n`);
