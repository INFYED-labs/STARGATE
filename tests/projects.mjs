import { mkdtempSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
const root = mkdtempSync("target/large-");
const file = root + "/main.sg";
const ids = Array.from({ length: 128 }, (_, i) => i);
for (const i of ids) {
  writeFileSync(
    `${root}/unit${i}.sg`,
    `gate inc${i}(x:int)->int{_=>give x+${i};}\ngate twice${i}(x:int)->int{_=>give inc${i}(x)*2;}\ngate eval${i}()->int{_=>give twice${i}(1);}`,
  );
}
const groups = Array.from({ length: 8 }, (_, i) => i);
const input = [
  ...ids.map((i) => `import unit${i};`),
  ...groups.map(
    (i) =>
      `gate group${i}()->int{_=>give ${ids
        .slice(i * 16, (i + 1) * 16)
        .map((j) => `eval${j}()`)
        .join("+")};}`,
  ),
  `gate main()->int{_=>give ${groups.map((i) => `group${i}()`).join("+")};}`,
].join("\n");
writeFileSync(file, input);
function cli(command) {
  const result = spawnSync(
    "target/release/stargate",
    [command, file, "--modules", root],
    { encoding: "utf8", timeout: 20000 },
  );
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}
const count = JSON.parse(cli("inspect")).gates.length;
assert.equal(count, 393);
const expected = ids.reduce((a, b) => a + 2 * (b + 1), 0);
assert.equal(cli("run"), String(expected));
const exe = cli("build");
const binary = spawnSync(exe, [], { encoding: "utf8" });
assert.equal(binary.status, 0);
assert.equal(binary.stdout.trim(), String(expected));
console.log(
  "PASS",
  ids.length,
  "modules",
  count,
  "gates, VM and native:",
  expected,
);
