import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const wasm = readFileSync("target/playground/sg.wasm");
const html = readFileSync("dist/index.html", "utf8");
assert(html.includes(wasm.toString("base64")));
assert(!html.includes("__SAMPLES__"));
const module = new WebAssembly.Module(wasm);
assert.deepEqual(WebAssembly.Module.imports(module), []);
function run(text, input) {
  const x = new WebAssembly.Instance(module).exports;
  const src = Buffer.from(text);
  const ptr = x.sg_buffer();
  new Uint8Array(x.memory.buffer, ptr, src.length).set(src);
  const n = x.sg_run(src.length, Number(input !== undefined), input ?? 0n);
  return [n > 0, Buffer.from(x.memory.buffer, ptr, Math.abs(n)).toString()];
}
const example = (k) => readFileSync(`examples/${k}.sg`, "utf8");
for (const [name, input, expected] of [
  ["gcd", undefined, "21"],
  ["input", 21n, "42"],
  ["root", 81n, "9"],
  ["series", undefined, "1800030000"],
])
  assert.deepEqual(run(example(name), input), [true, expected]);
assert.deepEqual(run(example("root")), [false, "denied: missing input grant"]);
assert.deepEqual(run(example("series").replace("60000", "12")), [
  false,
  "main: leave violated",
]);
assert.deepEqual(run("gate main()->int{_=>give 17*3;}"), [true, "51"]);
assert.equal(run("gate main()->int{_=>give false;}")[0], false);
console.log("Wasm smoke checks passed");
