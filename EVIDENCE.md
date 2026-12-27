# 0.4 development checks · Apple Silicon macOS

- 46 Rust integration tests and 14 extended native/VM comparisons passed locally. `node tests/projects.mjs` produced 128 modules and 393 gates; the previous limit rejected the project; linked inspection, VM and compiled executable now agree on 16512. Synthetic scaling evidence, not production certification.
- `node tests/chat.mjs` uses a loopback fixture that waits for the first visible token before completing. It splits a multibyte character, rejects changed ports and tests five failed turns without a history change. Separate manual test with Qwen2.5 1.5B Q4_K_M under llama.cpp: a fresh process recalled ORBIT from an earlier turn. This tests context replay, not training.
- Pure workers are bounded and use copies. Errors and fuel exhaustion propagate on await. The rebuilt Wasm passed the smoke suite; the playground ran at 375, 390 and 1280 px. Worker threads and local memory are not browser features.
- Inherited: OS threads, curl HTTP transport, SSE, Rust, LLVM and JSON. The task effect and ticket integration are implemented in this compiler; no claim of research novelty. No security certification or unlimited-scale guarantee. Earlier version-specific results below are historical.

# 0.3 extended development snapshot — Apple Silicon macOS

Baseline `a935a67` exhausted the cell budget at 1,024 sequential pushes. New prefix views reached 50,000 (`tests/extended.rs`); the separate buffer test does 50,000 in-place writes and checks the original snapshot. Single samples for 512 appends: 231 µs baseline vs 21 µs after; not a controlled performance study. Old 10,000-tick exhaustion fixture now runs out of fuel first; the test supplies 100,000 ticks to hit the unchanged 65,536 array-view limit. Native rank formerly rejected; it now checks for LLVM fdiv and the binary runs against independent expected outputs.

- 44 Rust integration tests. `node tests/native-profile.mjs`: 14 CLI VM vs ARM64 vs expected cases. Both paths share primitives, so agreement is not a compiler proof. Async test server withholds replies until both requests arrive. WebAssembly import check and smoke tests, desktop and mobile browser checks. No x86 test, no dependency advisory clearance.
- `node tests/model.mjs PORT`: 12/12 regression cases on local Qwen2.5 1.5B Q4_K_M via llama.cpp, CPU, context 1024, deterministic sampling requested. The first prompt treated a joke as addition, a subsequent one over-refused. On eight new prompts the next version missed rectangle area and division. Final examples and explicit unsupported-operation filter were adjusted using these results: this is not a blind accuracy estimate. The model is not bundled. Misrouting, paraphrases and prompt injection remain possible. This test agent has no arbitrary tools.
- Inherited: Rust, LLVM, serde_json, standard linear ownership concepts, HTTP, JSON Pointer and local model inference. Project work: gate language integration, snapshot/buffer split, linear request tickets and scalar ABI lowering. No claim of novel theory.
- Rollback: use a separate checkout at a935a67 and rebuild. Keep the CLI together with its matching runtime. No remote release in this milestone.

# Historical 0.1 local milestone record (before the 0.2 candidate)

## 0 — invention and design
Three candidates, sources and decisions: RESEARCH.md and SPEC.md. Small swap and notation probes in research/. The transition design did not beat saved temporaries on correctness. The side-table fault is avoidable in both designs. The notation chosen was not the shortest. No comprehension, ambiguity-frequency or model-generation experiment. Original work here is the specific grammar, typed transition representation, exact-use enforcement at each arm, and edit boundary implemented for this project. Prior concepts include guarded commands, state machines, simultaneous updates, linear typing, checked arithmetic, contracts, capabilities and LLVM SSA. No evidence of worldwide uniqueness. No external codebase was used as the frontend. Research is preliminary; not a literature or intellectual-property clearance.

## 1–2 — working foundation, restricted safety profile
17 Rust integration tests including 12 native fixtures, 10,000 square-root outputs compared against Rust i64::isqrt, absolute value across -500..500, 2,680 single-byte mutation attempts on one seed (crash smoke, not coverage-guided fuzzing). Swapping tuple slots, invalid types, missing default, unauthorized reads, overflow, unconsumed resources, repeated moves, predicate failures and fuel exhaustion tested. Parcel rebinding uses a fresh slot to prevent the old name becoming live again. No real file handles, pointers, heap collections, recoverable error union, concurrency, multi-file imports, standard library or unsafe boundary. No claim of soundness proof. Acyclic calls plus bounded transitions trade expressiveness for predictability.

## 3 — native slice
Mach-O arm64 verified with file; Euclid and series executed both ways. tests/native.rs compares status against expected codes and successful values against VM. Both use the same lowering, so shared defects can survive. LLVM invoked at -O2. No x86 testing, dynamic native inputs, SIMD study, LTO, Cranelift benchmark or native speed claim. Closed programs can be constant-folded; use equivalent runtime inputs before performance comparisons.

Local optimized sample (examples/measure.rs, 11 batches, medians, series.sg):

| Work | ns/op | range |
|---|---:|---:|
| Parse + static checks + fold | 5238 | 3788–12043 |
| VM incl. contracts and fuel | 1582822 | 1568358–1619722 |
| Rust checked loop without fuel | 31717 | 31396–33031 |

VM about 50x slower here; not an equal-safety comparison. Compiler 650272 bytes. Earlier series executable 50056 bytes, one native build 0.06 s wall, 37224448 bytes max RSS. Root sweep 0.05 s wall, 2113536 bytes max RSS, includes process startup. No isolation of verification cost from execution. Do not generalize single-machine measurements.

## 4–5 — partial verification and tooling
`verify` checks one execution; `sweep` enumerates inclusive inputs (1–10000 values, shared 1000000 ticks) and stops on first error. Both report universal correctness unknown. The root mutant with step 2 fails leave at input 1. No SMT proof, no certificate, no inference of intent, no guaranteed termination. Limits: 65536 source bytes, 8192 tokens, 80 bytes/token, 64 gates, 1024 slots per gate, parser depth 32 and binary expression span cap 128 tokens, 100000 ticks per ordinary run. Fuel is per header visit, not instruction.

Protocol v1: `inspect FILE` JSON lists gate names, argument and return types, effect, calls, contract AST strings and local gate.binding IDs stable under unrelated edits. `propose FILE gate.binding EXPR` rejects comments and structural delimiters, edits only one RHS span, recompiles, preserves local types, runs without grants and prints candidate source only on success. Failure emits JSON on stderr. Owner compares candidate with original and reruns external tests; discard stdout to roll back. No commit endpoint. Does not prevent arbitrary host writes by an agent given filesystem credentials, vacuous contracts, changing behavior outside covered inputs or weakening indirectly specified properties. Protect original, compiler and oracle separately. Full recheck, no incremental cache, no automatic repairs. Audit warns about unreachable gates, constant guards and unused bindings; never a deploy verdict. Unused does not mean safe to remove (it can trap). No measured false-positive rate or architectural policy engine.

## 6–7 — not complete
No acceptance apps or self-hosting. No independent hidden suite, cross-language compiler proof, formal security review or AI token/repair metrics. cargo-audit unavailable and offline install failed; lockfile and cargo metadata show no third-party crates. Does not audit toolchain or OS. These measurements predate the browser playground. They do not measure WebAssembly performance. Highest-value next gate: owner supplies an unseen task, expected results and at least one deliberately incorrect edit. Compare both paths against that oracle, then add dynamic native inputs and repeat. Before public release review naming conflicts, provenance, security, benchmark fairness and explicit owner approval.

## 0.4 self-hosting subset and macOS app

Fresh checks on 2026-12-27 (Apple silicon, Node 26.14, Rust 26.14.0): `node bootstrap/test.mjs` produces A == B == C at sha256 099a2ef93ffdaa6b92120c676aeeaa8214bdf392ffd385b293aedc2fca6700e1 (3161 bytes), and an independent program prints 2307 under both the Rust VM and SG1. The seed is the existing Rust compiler, not a STARGATE-built compiler; no hardcoded answers, compiler builtins or host parsing were used. This is a fixed point for a small subset, not a compiler for STARGATE.

`bash mac/test.sh fixture` passes all eleven checks, including visible output before exit, incremental reply, split UTF-8, failure, cancellation, opt-in history and the AppKit harness. It writes screenshots under `target/mac-test-fixture/`. With a local Qwen2.5 1.5B Q4_K_M server on 127.0.0.1:18439, `bash mac/test.sh real 18439` passes: visible output before exit, incremental reply and the real AppKit harness. That proves this Mac's display and process boundary with a real model, not browser streaming, cross-platform behaviour or production latency.

CI on main is green (run 52042498318) after switching the playground build to a Cargo crate (`web/Cargo.toml`, `web/Cargo.lock`): a clean checkout previously failed because the wasm sysroot was absent and the prebuilt rlib did not exist. `web/build.mjs` adds the target through rustup and retries once.
