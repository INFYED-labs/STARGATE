// Build the matching CLI and static runtime with cargo build --workspace --release first.
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
const tmp = mkdtempSync("target/sg-");
const sg = "./target/release/stargate";
const run = (exe, args, input) => {
  const p = spawnSync(exe, args, { input, encoding: "utf8", timeout: 20000 });
  if (p.error) throw p.error;
  return p;
};
let total = 0;
for (const [src, cases] of [
  [
    "examples/rank.sg",
    [
      [90, "1"],
      [50, "2"],
      [75, "1"],
    ],
  ],
  ["examples/mutate.sg", [[null, "312"]]],
  [
    "examples/calculator.sg",
    [
      ["15*6", "Result: 90"],
      ["1/0", 21],
    ],
  ],
  [
    "examples/profile.sg",
    [
      ['{"key":"a","weight":25}', "2.5"],
      ["{}", 28],
      ["{", 28],
    ],
  ],
  ["gate main()->f64{_=>give pow(2.0,3.0)+sqrt(9.0);}", [[null, "11"]]],
  ["gate main()->int{_=>give get(ints(3),1);}", [[null, 28]]],
  ["gate main()->int{0.0/0.0 != 0.0/0.0=>give 9;_=>give 8;}", [[null, "9"]]],
  ["gate main()->int{_=>give trunc(1.0/0.0);}", [[null, 28]]],
  [
    "gate main()->f64{a:=thaw(floats(1.0));b:=write(a,0,2.5);_=>give get(freeze(b),0);}",
    [[null, "2.5"]],
  ],
]) {
  let file = src;
  if (src.startsWith("gate ")) {
    file = `${tmp}/${total}.sg`;
    writeFileSync(file, src);
  }
  const build = run(sg, ["build", file]);
  assert.equal(build.status, 0, build.stderr);
  const bin = build.stdout.trim();
  for (const [arg, want] of cases) {
    const data = typeof arg === "string";
    const vm = run(sg, [
      "run",
      file,
      ...(arg === null ? [] : [data ? "--text" : "--input", String(arg)]),
    ]);
    const native = run(
      bin,
      arg === null ? [] : [data ? "--stdin" : String(arg)],
      data ? arg : undefined,
    );
    if (data) assert.equal(run(bin, []).status, 27);
    if (typeof want === "string") {
      for (const result of [vm, native]) {
        assert.equal(result.status, 0, result.stderr);
        assert.equal(result.stdout, want + "\n");
      }
    } else {
      assert.equal(vm.status, 1);
      assert.equal(native.status, want, native.stderr);
    }
    total++;
  }
}
console.log(`${total} native / VM / expected results matched`);
