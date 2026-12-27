# STARGATE

**A research programming language for explicit state transitions and executable contracts.**

Infyed Labs · 0.3.0-dev · Experimental · `.sg`

### Try the local 0.3 profile

```sh
cargo build --workspace --release --locked
sg=./target/release/stargate
$sg run examples/rank.sg --input 90     # 1 (first maximum of 0.25, 0.90, 0.75)
$sg run examples/rank.sg --input 50     # 2
$sg run examples/stamp.sg --clock --text hello
$sg verify examples/rank.sg --json --input 75
$sg inspect examples/rank.sg --json
$sg modify examples/rank.sg --json '["main.scores","floats(1.0,0.5)"]' --input 90
$sg bench
```

`src/front.rs` parses gates. `lower.rs` checks contracts, grants and types and emits slot instructions. `vm.rs` dispatches numeric operations to `numeric.rs`; `web/bridge.rs` exposes the same VM to the playground. `main.rs` owns host file and time decisions. See the 0.3 addendum in SPEC.md for limits.

STARGATE programs describe what must hold on entry, after each state transition and before returning a value. A handwritten Rust frontend checks types, ownership and declared effects, then lowers programs to a typed slot IR shared by an interpreter and an LLVM backend.

[Language specification](SPEC.md) · [Examples](examples/) · [Research](RESEARCH.md) · [Measurements](EVIDENCE.md) · [Security](SECURITY.md) · [Contributing](CONTRIBUTING.md)

```text
gate countdown(n: int) -> int
    enter n >= 0
    hold n >= 0
    leave result == 0 {
    n == 0 => give n;
    _ => next(n - 1);
}

gate main() -> int {
    _ => give countdown(5);
}
```

`next` replaces the whole parameter tuple simultaneously. Change the decrement to `2` and the **hold** check catches the transition below zero. Running a contract is not a mathematical proof.

## Quick start

Tested on Apple Silicon macOS with Rust/Cargo 1.100.0 and Apple Clang 21.0.0. Use a recent stable Rust with edition 2024 support. The sole direct registry dependency is `serde_json`. Fetch once with `cargo fetch --locked` for offline builds. Native builds and the full test suite require `/usr/bin/clang` (Xcode Command Line Tools on macOS).

```sh
git clone https://github.com/INFYED-labs/STARGATE.git
cd STARGATE
cargo build --workspace --release --locked
./target/release/stargate run examples/gcd.sg  # 21
```

## Scope

- **Available:** integers, bits, linear parcels, immutable bindings, calls to earlier gates, guarded transitions, bounded execution, integer and byte grants, checked byte slices, decimal conversion, diagnostics, agent proposals numeric arrays, linear buffers, binary64, records, dictionaries, JSON, local imports, clock snapshots, restricted async model calls and native compilation of pure/data programs.
- **Not available:** arbitrary array element types, Unicode string operations, arbitrary recursion, unrestricted guest I/O, general task scheduling, self-hosting or a proof checker. This is not a production sandbox.
- **Browser:** [build the playground](web/README.md) from the same Rust frontend and VM. The browser does not invoke Clang.

## Process text or a small file

```sh
sg=./target/release/stargate
$sg run examples/calculator.sg --text '-36*7'  # Result: -252
$sg run examples/lines.sg --data README.md     # compare with wc -l README.md
bin=$($sg build examples/root.sg) && "$bin" 144  # 12
```

The calculator accepts one binary integer operation, not a complete expression grammar. `--data` passes a read-only snapshot of at most 65,536 bytes; guest code cannot open paths. For a native data program, pipe to `"$bin" --stdin`. New built-in function names can conflict with older gate names. See [the language spec](SPEC.md) for limits.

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

## Reproduce the evidence

```sh
cargo fmt --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo test --release --all-features --locked --offline
cargo run --release --locked --offline --example measure
/usr/bin/time -l ./target/release/stargate sweep examples/root.sg 0 9999
rustc research/compare.rs -o target/compare && target/compare
rustc research/count.rs -o target/count && target/count
```

Tests assume standard Cargo target directory and macOS clang. Fresh build and test paths use process IDs; if reused, switch to a fresh checkout rather than overwriting artifacts. See SPEC.md, SECURITY.md, RESEARCH.md and EVIDENCE.md.