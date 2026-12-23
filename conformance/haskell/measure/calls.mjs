// Calls one of the two WebAssembly modules under node:
//
//   node calls.mjs rust GLUE - QUESTION STORE AT [TODO]
//   node calls.mjs haskell GLUE WASM QUESTION STORE AT [TODO]
//
// GLUE is the `web/prodrome.js` of prodrome-wasm, or the JavaScript that
// `post-link.mjs` writes for the Haskell module. The answer goes to standard
// output, one line for each todo or knot. Standard error holds two times in
// milliseconds: from the text of the store to the answer of the module, and
// from the bytes of the module to that answer.
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { WASI } from "node:wasi";

const [kind, glue, wasm, question, file, at, todo] = process.argv.slice(2);
const store = readFileSync(file, "utf8");
const window = ["2026-09-01T00:00:00", "2026-10-01T00:00:00"];
const module_ = await import(pathToFileURL(resolve(glue)));

// Each caller loads its module from the bytes and returns the question, as a
// function of the text of the store that gives the lines of the answer late,
// so that the clock stops when the module returns.
const callers = {
  async rust() {
    const bytes = readFileSync(join(dirname(glue), "prodrome_bg.wasm"));
    const start = performance.now();
    module_.initSync({ module: bytes });
    const replica = (text) => new module_.Todos(JSON.stringify(text.split("\n").filter(Boolean)));
    const number = (value) => (typeof value === "number" ? String(value) : "none");
    const questions = {
      list(text) {
        const answer = replica(text).entries(at, "[]");
        return () => JSON.parse(answer).entries.map((row) => `${row.todo} ${number(row.value)}`);
      },
      series(text) {
        const { prices } = JSON.parse(replica(text).prices(at, "[]"));
        const link = module_.link_node(prices[0].genesis, todo, JSON.stringify(prices));
        const answer = module_.series_knots(link, ...window, "{}");
        // An instant is printed in microseconds, as the Haskell prints it.
        const micros = (instant) => Date.parse(`${instant}Z`) * 1000;
        return () => JSON.parse(answer).knots.map(([instant, value]) => `${micros(instant)} ${number(value)}`);
      },
    };
    return { start, ask: questions[question] };
  },
  async haskell() {
    const bytes = readFileSync(wasm);
    const start = performance.now();
    const exports = {};
    // The runtime of GHC exits at its start without a program name.
    const wasi = new WASI({ version: "preview1", args: ["haskell"] });
    const { instance } = await WebAssembly.instantiate(bytes, {
      ghc_wasm_jsffi: module_.default(exports),
      wasi_snapshot_preview1: wasi.wasiImport,
    });
    Object.assign(exports, instance.exports);
    wasi.initialize(instance);
    const ask = (text) => {
      const answer = question === "series" ? exports.series(text, at, todo) : exports[question === "list" ? "todos" : question](text, at);
      return () => answer.split("\n").filter(Boolean);
    };
    return { start, ask };
  },
};

const { start, ask } = await callers[kind]();
const asked = performance.now();
const lines = ask(store);
const end = performance.now();
process.stdout.write(lines().map((line) => line + "\n").join(""));
process.stderr.write(`${end - asked} ${end - start}\n`);
