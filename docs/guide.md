# STARGATE · Field guide

Run commands at the project root after `cargo build --workspace --release --locked`. See the [project introduction](../README.md) and [language reference](../SPEC.md).

## Local streaming chat

Start a trusted local llama.cpp server (instructions below). Replace 18765 with the actual port. Use short turns appropriate to the model's context. These commands opt into saving text in a private directory under `target`:

```sh
sg=./target/release/stargate
printf '%s' 'Remember the word ORBIT. Reply OK.' | "$sg" chat --post 18765 --memory target/local-chat
printf '%s' 'What word did I give you?' | "$sg" chat --post 18765 --memory target/local-chat
```

Omit `--memory DIR` for a stateless request. The parent must already exist; the final directory is created private. Named history is plaintext and rolling: at most eight completed exchanges and 32 KiB serialized. No weights change. Reusing a directory sends that history to the selected model on the same port. A port is **not** authenticated. Do not use secrets. The host may display partial output before reporting a broken stream. It does not commit that turn on stream failure.

`examples/chat.sg` constructs the request. `src/chat.rs` runs that program, sends the result via system curl, parses SSE and handles storage. This chat is separate from the restricted action chooser in `examples/agent.sg`. A model response cannot invoke a shell.

## Independent tasks

```sh
./target/release/stargate run examples/parallel.sg --text ' ORBIT '
# orbit:7
```

`spawn(normalize, payload)` runs a pure bytes-to-bytes gate in a worker. Calling `await` consumes the ticket. The caller can start another job before waiting. No shared mutable arena or inherited network grant.

## Process text or a small file

```sh
sg=./target/release/stargate
$sg run examples/calculator.sg --text '-36*7'  # Result: -252
$sg run examples/lines.sg --data README.md     # compare with wc -l README.md
bin=$($sg build examples/root.sg) && "$bin" 144  # 12
```

The calculator accepts one binary integer operation, not a complete expression grammar. `--data` passes a read-only snapshot of at most 65,536 bytes; guest code cannot open paths. For a native data program, pipe to `"$bin" --stdin`. New built-in function names can conflict with older gate names. See [the language spec](../SPEC.md) for limits.

## Run from the project root

```sh
cargo build --workspace --release --locked
sg=./target/release/stargate
$sg check examples/gcd.sg
$sg run examples/gcd.sg                 # 21
$sg ir examples/gcd.sg
$sg verify examples/series.sg           # 1800030000, trace only
$sg run examples/root.sg --input 81     # 9
$sg sweep examples/root.sg 0 9999
$sg audit examples/series.sg
$sg inspect examples/series.sg
$sg propose examples/series.sg main.count '30000 * 2'
$sg propose examples/series.sg main.count '12'  # intentional rejection
bin=$($sg build examples/gcd.sg) && file "$bin" && "$bin"
```

`build` leaves program.ll and program in a new sg-build-PID directory. Requires /usr/bin/clang, host libc and linker. No clock, network or simultaneous numeric and byte input. Runtime traps exit 28. For `main` with `! input`, supply one signed decimal argument at runtime. Missing, invalid and overflowing arguments exit 27. Native process: result on stdout, exit 0. Exits 21 arithmetic, 22 fuel unknown, 23 enter, 24 hold, 25 leave, 26 explicit failure (numeric payload on stdout). Always check status before reading a number. Interpreter reports failures on stderr with exit 1. Native and VM error presentation differs.

## Follow a program through the compiler

Open examples/gcd.sg. The last rule computes both new values from the old tuple. With (1071,462) it transfers to (462,147), then (147,21), then (21,0). `give` now returns 21. `enter` runs only on the initial call, `hold` also after each transition, `leave` just before return. These predicates alone do not specify greatest common divisor: try a different positive return value and see what the tests catch that the contract misses.

- src/front.rs: hand lexer, precedence parser, AST and byte spans. No regex translation.
- src/lower.rs: resolve names, infer locals, check effects, reject invalid resource use, attach checks to shared gate headers and exits. Fold only successful constant binary operations. A failed fold stays executable because the branch might never run.
- src/lib.rs: typed slot IR and checked arithmetic. src/vm.rs executes it directly. src/native.rs maps the same operations to LLVM blocks, overflow intrinsics and guarded division. LLVM optimizes the generated code. Extended programs link `libsg_support.a` next to the CLI for checked data operations. Rebuild both with `--workspace`.
- src/agent.rs: inspection and non-mutating proposals. src/main.rs: host authority, file limits and backend invocation. tests/ exercises both routes. research/ holds the design probes. No external parser, runtime framework, package manager for guests, server or database needed.

## Local agent (opt-in, not Matrix 01)

Start your own llama.cpp server in a separate terminal with a compatible instruct GGUF. Only grant a port you control. The server sees the goal, not the numbers. No API key or external account required.

```sh
llama-server -m /path/to/model.gguf --host 127.0.0.1 --port 18765 --alias local -c 1024 -np 1 -ngl 0 -t 3
```

From the project root after the workspace build:

```sh
sg=./target/release/stargate
$sg run examples/agent.sg --modules examples --post 18765 --text '{"goal":"Multiply these numbers","a":17,"b":6}'
node tests/model.mjs 18765
$sg run examples/mutate.sg  # 312 after 50,000 writes
bin=$($sg build examples/profile.sg) && printf '%s' '{"key":"rank","weight":25}' | "$bin" --stdin
node tests/native-profile.mjs
```

`agent.sg` parses the input, constructs a chat request and awaits a ticket. `actions.sg` rejects unknown labels and several unsupported operations, then performs checked arithmetic. Failure 42 means refusal. A small model can still pick the wrong allowed tool. This is a one-turn tool router, not a general assistant. `src/net.rs` handles transport, not action selection. Use `--modules` only with trusted source directories.

## Self-hosting subset (SG1)

`bootstrap/compiler.sg` compiles itself. It is a subset, not the full language: a Rust VM is the seed, and a separate Node stack machine executes SG1 bytecode. The fixed point is A == B == C for the compiler source, and an independent program still runs:

```sh
node bootstrap/test.mjs
```

See bootstrap/README.md for what the experiment does and does not show. The full compiler self-hosting is not reached.

## Native macOS app

`mac/` builds a local AppKit window that drives the release CLI. Build and run the isolated fixture:

```sh
bash mac/build.sh fixture
bash mac/test.sh fixture
```

`mac/test.sh real PORT` requires a trusted local endpoint and is opt-in; it does not run in CI. The normal app is `open target/mac-app/STARGATE.app` after `bash mac/build.sh`.

## Reproduce the evidence

```sh
cargo fmt --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo test --release --all-features --locked --offline
cargo run --release --locked --offline --example measure
node tests/chat.mjs
node tests/projects.mjs
node tests/native-profile.mjs
/usr/bin/time -l ./target/release/stargate sweep examples/root.sg 0 9999
rustc research/compare.rs -o target/compare && target/compare
rustc research/count.rs -o target/count && target/count
```

Tests assume standard Cargo target directory and macOS clang. Fresh build and test paths use process IDs; if reused, switch to a fresh checkout rather than overwriting artifacts. See SPEC.md, SECURITY.md, RESEARCH.md and EVIDENCE.md.