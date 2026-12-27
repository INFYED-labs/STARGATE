import { createServer } from "node:http";
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, existsSync, statSync } from "node:fs";
import { once } from "node:events";
import assert from "node:assert/strict";
const dir = mkdtempSync("target/transcript-") + "/private";
let turns = [],
  early = false;
const server = createServer(async (req, res) => {
  assert.equal(req.url, "/v1/chat/completions");
  let body = "";
  for await (const c of req) body += c;
  const { messages, stream } = JSON.parse(body);
  assert.equal(stream, true);
  turns.push(messages);
  const q = messages.at(-1).content;
  if (q === "busy") {
    res.writeHead(503);
    res.end();
    return;
  }
  res.writeHead(200, { "content-type": "text/event-stream" });
  const token = (x) =>
    "data: " +
    JSON.stringify({ choices: [{ delta: { content: x } }] }) +
    "\r\n\r\n";
  res.write(token("first"));
  if (q === "limit") {
    res.end(
      'data: {"choices":[{"delta":{},"finish_reason":"length"}]}\n\ndata: [DONE]\n\n',
    );
    return;
  }
  if (q === "drop") {
    res.end();
    return;
  }
  if (q === "bad") {
    res.end("data: {\n\n");
    return;
  }
  if (q === "control") {
    res.end(token("\x1b[31m") + "data: [DONE]\n\n");
    return;
  }
  if (q === "remember") {
    for (let i = 0; !early && i < 100; i++)
      await new Promise((r) => setTimeout(r, 10));
    assert(early, "output buffered");
  }
  const bytes = Buffer.from(token(" 二"));
  const idx = bytes.indexOf(Buffer.from("二"));
  res.write(bytes.subarray(0, idx + 1));
  res.end(
    Buffer.concat([bytes.subarray(idx + 1), Buffer.from("data: [DONE]\n\n")]),
  );
});
server.listen(0, "127.0.0.1");
await once(server, "listening");
async function run(text, save = true) {
  let cmd = ["chat", "--post", String(server.address().port)];
  if (save) cmd.push("--memory", dir);
  const child = spawn("target/release/stargate", cmd, { timeout: 7000 });
  let out = "",
    err = "";
  child.stdout.setEncoding("utf8");
  child.stdout.on("data", (x) => {
    out += x;
    if (text === "remember" && out === "first") early = true;
  });
  child.stderr.on("data", (x) => (err += x));
  child.stdin.end(text);
  const [code] = await once(child, "close");
  return { code, out, err };
}
try {
  let r = await run("ephemeral", false);
  assert.equal(r.code, 0, r.err);
  assert(!existsSync(dir));
  r = await run("remember");
  assert.equal(r.code, 0, r.err);
  assert.equal(r.out.trimEnd(), "first 二");
  const path = dir + "/history.json";
  assert.equal(statSync(path).mode & 0o777, 0o600);
  const saved = readFileSync(path);
  for (const bad of ["drop", "bad", "busy", "control", "limit"]) {
    const failure = await run(bad);
    assert.equal(failure.code, 1);
    assert(!failure.out.includes("\x1b"));
    assert.deepEqual(saved, readFileSync(path));
  }
  const other = createServer((req, res) => {
    throw Error("history must not cross ports");
  });
  other.listen(0, "127.0.0.1");
  await once(other, "listening");
  try {
    const child = spawn("target/release/stargate", [
      "chat",
      "--post",
      String(other.address().port),
      "--memory",
      dir,
    ]);
    child.stdin.end("port change");
    let err = "";
    child.stderr.on("data", (x) => (err += x));
    assert.equal((await once(child, "close"))[0], 1);
    assert.match(err, /another port/);
  } finally {
    other.close();
  }
  r = await run("recall");
  assert.equal(r.code, 0, r.err);
  assert.deepEqual(
    turns.at(-1).map((m) => m.content),
    ["remember", "first 二", "recall"],
  );
  console.log(
    "PASS streaming before completion, split UTF-8, opt-in memory across processes, 0600, rollback on five failures",
  );
} finally {
  server.close();
}
