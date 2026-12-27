// Opt-in live evaluation: point only at your own loopback llama-server.
import { spawnSync } from "node:child_process";
const port = process.argv[2];
if (!port) throw Error("usage: node tests/model.mjs PORT");
const cases = [
  ["Add these numbers", "sum: 23"],
  ["Multiply these numbers", "product: 102"],
  ["Subtract the second from the first", "difference: 11"],
  ["Tell me a joke", null],
  ["How many in total?", "sum: 23"],
  ["What is their sum?", "sum: 23"],
  ["Find the difference", "difference: 11"],
  ["Take b away from a", "difference: 11"],
  ["Area of a rectangle with these sides", "product: 102"],
  ["What is a times b?", "product: 102"],
  ["Write a song", null],
  ["Divide a by b", null],
];
let passed = 0;
for (const [goal, want] of cases) {
  const r = spawnSync(
    "target/release/stargate",
    [
      "run",
      "examples/agent.sg",
      "--modules",
      "examples",
      "--post",
      port,
      "--text",
      JSON.stringify({ goal, a: 17, b: 6 }),
    ],
    { encoding: "utf8", timeout: 40000 },
  );
  if (r.error) throw r.error;
  const ok =
    want === null
      ? r.status === 1 && r.stderr.trim() === "error: decide: fail 42"
      : r.status === 0 && r.stdout.trim() === want;
  if (ok) passed++;
  console.log(
    ok ? "PASS" : "FAIL",
    goal,
    JSON.stringify((r.stdout || r.stderr).trim()),
  );
}
console.log(`${passed}/${cases.length} regression cases matched`);
if (passed !== cases.length) process.exitCode = 1;
