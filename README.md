# STARGATE 0.1 • Infyed Labs

Local research compiler, not a general-purpose release. No registry dependencies. Tested on Apple Silicon macOS with rustc/cargo 1.100.0 and Apple clang 21.0.0. No Python, JS, Rust or C evaluation of `.sg` programs. clang consumes LLVM IR, not generated C. No installer, global PATH changes or website.

## Run from the project root

```sh
cargo build --release --locked --offline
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

`build` leaves program.ll and program in a new sg-build-PID directory. Requires /usr/bin/clang, host libc and linker. Pure modules only. Native process: result on stdout, exit 0. Exits 21 arithmetic, 22 fuel unknown, 23 enter, 24 hold, 25 leave, 26 explicit failure (numeric payload on stdout). Always check status before reading a number. Interpreter reports failures on stderr with exit 1. Native and VM error presentation differs.

## Follow a program through the compiler

Open examples/gcd.sg. The last rule computes both new values from the old tuple. With (1071,462) it transfers to (462,147), then (147,21), then (21,0). `give` now returns 21. `enter` runs only on the initial call, `hold` also after each transition, `leave` just before return. These predicates alone do not specify greatest common divisor: try a different positive return value and see what the tests catch that the contract misses.

- src/front.rs: hand lexer, precedence parser, AST and byte spans. No regex translation.
- src/lower.rs: resolve names, infer locals, check effects, reject invalid resource use, attach checks to shared gate headers and exits. Fold only successful constant binary operations. A failed fold stays executable because the branch might never run.
- src/lib.rs: typed slot IR and checked arithmetic. src/vm.rs executes it directly. src/native.rs maps the same operations to LLVM blocks, overflow intrinsics and guarded division. LLVM optimizes the generated code. No guest runtime library beyond libc for native printing and exits.
- src/agent.rs: inspection and non-mutating proposals. src/main.rs: host authority, file limits and backend invocation. tests/ exercises both routes. research/ holds the design probes. No external parser, runtime framework, package manager for guests, server or database needed.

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

Tests assume standard Cargo target directory and macOS clang. Fresh build and test paths use process IDs; if reused, switch to a fresh checkout rather than overwriting artifacts. See SPEC.md, SECURITY.md, RESEARCH.md and EVIDENCE.md. No owner acceptance or release implied.
