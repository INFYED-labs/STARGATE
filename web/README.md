# Browser playground

From the repository root, with Node.js 20+ and rustup:

```sh
rustup target add wasm32-unknown-unknown
node web/build.mjs
node web/test.mjs
```

Open `dist/index.html` directly. No application server, JavaScript dependencies or third-party assets are needed. The build uses Cargo for `src/lib.rs` and its locked dependencies, then rustc with `web/bridge.rs`, then embeds Wasm and the `.sg` examples in the template. Only deploy the generated HTML from a clean build, not the repository. The GitHub links assume the canonical repository on main.

The worker creates a fresh instance per run. It copies UTF-8 into a fixed buffer, calls `sg_run` with a separate grant flag and signed integer, and reads the result after refreshing the Wasm memory view. Nonnegative lengths mean success; negative lengths carry diagnostic text. Browser timeouts are unknown results. Use Ctrl/Command + Enter inside the editor to run.

Smoke test on desktop and touch: run gcd (21), root with 81 (9), remove its grant (denied), then edit the series count to 12 (leave violated). Reset restores the sample. Check both themes and narrow screens.
`sg_text` accepts source followed by a second UTF-8 region in the shared buffer, each limited to 65536 bytes. The grant checkbox distinguishes an empty string from a missing capability. The original `sg_run` grants no data.