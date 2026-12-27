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
compile(
  "--crate-name",
  "stargate",
  "--crate-type=rlib",
  "src/lib.rs",
  "-o",
  `${out}/libstargate.rlib`,
);
compile(
  "--crate-type=cdylib",
  "web/bridge.rs",
  "--extern",
  `stargate=${out}/libstargate.rlib`,
  "-o",
  `${out}/sg.wasm`,
);
const wasm = readFileSync(`${out}/sg.wasm`);
if (WebAssembly.Module.imports(new WebAssembly.Module(wasm)).length)
  throw Error("Unexpected host imports");
const samples = Object.fromEntries(
  ["gcd", "root", "input", "series", "calculator", "lines", "rank"].map((k) => [
    k,
    readFileSync(`examples/${k}.sg`, "utf8"),
  ]),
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