import { homedir } from "node:os";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL("../", import.meta.url)));
const out = "target/playground";
for (const d of [out, "dist"]) mkdirSync(d, { recursive: true });
const compile = (...args) =>
  execFileSync(
    "rustc",
    [
      "--edition=2024",
      "--target=wasm32-unknown-unknown",
      "-Copt-level=s",
      "-Cpanic=abort",
      "-Cstrip=symbols",
      "--remap-path-prefix",
      `${process.cwd()}=/project`,
      ...args,
    ],
    { stdio: "inherit" },
  );
const target = "wasm32-unknown-unknown";
const lib = `${out}/cargo/${target}/release`;
execFileSync(
  "cargo",
  [
    "build",
    "--locked",
    "--release",
    "--lib",
    "-p",
    "stargate",
    "--target",
    target,
    "--target-dir",
    `${out}/cargo`,
  ],
  { stdio: "inherit", env: {...process.env, CARGO_ENCODED_RUSTFLAGS:`--remap-path-prefix=${homedir()}=/home/sg\x1f--remap-path-prefix=${process.cwd()}=/project`}},
);
compile(
  "--crate-type=cdylib",
  "web/bridge.rs",
  "--extern",
  `stargate=${lib}/libstargate.rlib`,
  "-L",
  `dependency=${lib}/deps`,
  "-o",
  `${out}/sg.wasm`,
);
const wasm = readFileSync(`${out}/sg.wasm`);
if (wasm.includes(Buffer.from(homedir()+"/"))) throw Error("Unexpected home directory in Wasm");
if (WebAssembly.Module.imports(new WebAssembly.Module(wasm)).length)
  throw Error("Unexpected host imports");
const samples = Object.fromEntries(
  [
    "gcd",
    "root",
    "input",
    "series",
    "calculator",
    "lines",
    "rank",
    "mutate",
    "profile",
  ].map((k) => [k, readFileSync(`examples/${k}.sg`, "utf8")]),
);
const page = readFileSync("web/template.html", "utf8")
  .replace("__SAMPLES__", () =>
    JSON.stringify(samples).replaceAll("<", "\\u003c"),
  )
  .replace(
    /__(MARK|WORD|PRINT)__/g,
    (_, key) =>
      `data:image/png;base64,${readFileSync(`web/${key.toLowerCase()}.png`).toString("base64")}`,
  )
  .replace("__WASM__", wasm.toString("base64"));
writeFileSync("dist/index.html", page);
console.log(`Wasm ${wasm.length} bytes, page ${Buffer.byteLength(page)} bytes`);