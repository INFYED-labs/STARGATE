import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const wasm = readFileSync("target/playground/sg.wasm");
const html = readFileSync("dist/index.html", "utf8");
assert(html.includes(wasm.toString("base64")));
assert(!html.includes("__SAMPLES__"));
const module = new WebAssembly.Module(wasm);
assert.deepEqual(WebAssembly.Module.imports(module), []);
function run(text, input, data) {
  const x = new WebAssembly.Instance(module).exports;
  const src = Buffer.from(text);
  const ptr = x.sg_buffer();
  new Uint8Array(x.memory.buffer, ptr, src.length).set(src);
  const args = [src.length, Number(input !== undefined), input ?? 0n];
  let n;
  if (data === undefined) n = x.sg_run(...args);
  else {
    const b = Buffer.from(data);
    new Uint8Array(x.memory.buffer, ptr + src.length, b.length).set(b);
    n = x.sg_text(...args, b.length);
  }
  return [n >= 0, Buffer.from(x.memory.buffer, ptr, Math.abs(n)).toString()];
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
assert.deepEqual(run(example("calculator"), undefined, "-3*9"), [
  true,
  "Result: -27",
]);
assert.deepEqual(run(example("lines"), undefined, "a\nb\n"), [true, "2"]);
assert.deepEqual(run(example("lines"), undefined, ""), [true, "0"]);
assert.deepEqual(run(example("lines")), [false, "denied: missing data grant"]);
assert.deepEqual(run('gate main()->bytes{_=>give "";}'), [true, ""]);
assert.deepEqual(run(example("rank"), 90n), [true, "1"]);
assert.deepEqual(run(example("rank"), 60n), [true, "2"]);
assert.deepEqual(run("gate main()->f64{_=>give pow(2.0,3.0);}"), [true, "8"]);
assert.equal(run("gate main()->int{_=>give get(ints(),0);}")[0], false);
assert.deepEqual(run(example("mutate")), [true, "312"]);
assert.deepEqual(
  run(
    'gate main()->bytes ! data{_=>give text(pointer(json(data()),"/ok"));}',
    undefined,
    '{"ok":"yes"}',
  ),
  [true, "yes"],
);
assert.deepEqual(
  run(example("profile"), undefined, '{"key":"rank","weight":25}'),
  [true, "2.5"],
);
assert.equal(run(example("profile"), undefined, "{")[0], false);
assert.deepEqual(run('gate main()->bytes ! net{_=>give await(post("{}"));}'), [
  false,
  "denied: missing network grant",
]);
console.log("Wasm smoke checks passed");
