// Starts a WebAssembly module of GHC under node, from its bytes and the
// JavaScript that `post-link.mjs` writes for it, and gives its exports.
import { WASI } from "node:wasi";

export async function haskell(glue, bytes) {
  const exports = {};
  // The runtime of GHC exits at its start without a program name.
  const wasi = new WASI({ version: "preview1", args: ["haskell"] });
  const { instance } = await WebAssembly.instantiate(bytes, {
    ghc_wasm_jsffi: glue.default(exports),
    wasi_snapshot_preview1: wasi.wasiImport,
  });
  Object.assign(exports, instance.exports);
  wasi.initialize(instance);
  return exports;
}
