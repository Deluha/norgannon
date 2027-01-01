// How long does the engine of the page need for 50 MB, and how much memory? docs/code.md section 6.
//
// usage: cargo build -p page-engine --profile page --target wasm32-unknown-unknown
//        python3 score/large.py jobs short postgres     makes the logs, and runs the command on them
//        node web/speed.mjs [jobs|short|postgres ...]
//
// It runs in Node, which has the same kind of engine as Chromium. ENGINE=path takes another .wasm
// file. Each log gets a fresh copy of the engine, as in the page.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const ENGINE = process.env.ENGINE ?? here('../target/wasm32-unknown-unknown/page/page_engine.wasm');
// The page promises an answer within so many seconds.
const TARGET = 30;

const engine = await WebAssembly.compile(readFileSync(ENGINE));
const names = process.argv.length > 2 ? process.argv.slice(2) : ['jobs', 'short', 'postgres'];
console.log('file        seconds  target    memory');
for (const name of names) {
  const path = here(`../target/large/${name}.log`);
  if (!existsSync(path)) throw new Error(`there is no ${path}. Run: python3 score/large.py ${name}`);
  const [title, file] = [Buffer.from(`${name}.log`), readFileSync(path)];
  const began = performance.now();
  const { exports } = await WebAssembly.instantiate(engine, { env: { progress() {} } });
  let found = '';
  try {
    const at = exports.input(title.length, file.length) >>> 0;
    new Uint8Array(exports.memory.buffer).set(Buffer.concat([title, file]), at);
    if (exports.read(0) !== 0) found = 'it was refused';
    // The JSON, the screen and the marks: what the page asks for before it shows anything.
    else for (const what of [0, 1, 2]) exports.ask(what, 0);
  } catch (error) {
    found = `it failed: ${error.message}`;
  }
  const seconds = ((performance.now() - began) / 1000).toFixed(1);
  const memory = Math.round(exports.memory.buffer.byteLength / 1e6);
  console.log(`${name.padEnd(10)} ${seconds.padStart(8)} ${String(TARGET).padStart(7)} ${`${memory} MB`.padStart(9)}  ${found}`);
}
