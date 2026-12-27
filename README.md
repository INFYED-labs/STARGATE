![STARGATE — The Architecture of Correctness. An INFYED Labs pixel astronaut waving from orbit.](docs/stargate.png)

<div align="center">

**[Get started](#run-your-first-gate) · [Language](SPEC.md) · [Examples](examples/) · [Field guide](docs/guide.md) · [Evidence](EVIDENCE.md)**

`0.4.0-dev`　 `Rust → LLVM · VM · WebAssembly`　 `Experimental`

</div>

## STARGATE

A programming language for writing state transitions and checking the rules they must obey. A **gate** says what has to be true when it starts, each time its state changes and when it returns.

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

Try changing `n - 1` to `n - 2`. Starting at five, the program crosses zero. `hold` catches the first negative state instead of leaving you to diagnose a runaway loop. Passing one run is **not** a proof for all inputs.

## Run your first gate

From a checkout of this revision, with recent Rust, Cargo and Apple Command Line Tools:

```sh
cargo build --workspace --release --locked
sg=./target/release/stargate
$sg run examples/countdown.sg            # 0
$sg run examples/parallel.sg --text ' ORBIT '  # orbit:7
$sg verify examples/rank.sg --json --input 75
```

No model or account needed. For a native executable:

```sh
program=$($sg build examples/rank.sg) && "$program" 90   # 1
```

## Explore the project

| Try | What to look for |
| --- | --- |
| [Score ranking](examples/rank.sg) | Typed arrays, floating point and first-wins ties |
| [50,000 writes](examples/mutate.sg) | Move a buffer, then freeze it without changing the original |
| [Parallel tasks](examples/parallel.sg) | Two workers; every ticket consumed once |
| [Local model router](examples/agent.sg) | A model selects a label. A gate checks it before performing arithmetic. |
| [Streaming chat](docs/guide.md#local-streaming-chat) | Optional, private conversation history across CLI launches |
| [Browser playground](web/README.md) | Build the same VM for WebAssembly, without network access |

## What actually runs

The [Rust frontend](src/front.rs) parses `.sg` into a typed [intermediate representation](src/lib.rs) via [lowering](src/lower.rs). The [VM](src/vm.rs) runs it directly. The [native backend](src/native.rs) emits LLVM and links [runtime primitives](runtime/src/lib.rs) where needed. No generated high-level source.

| Capability | CLI VM | ARM64 native | Browser |
| --- | :---: | :---: | :---: |
| Gates, contracts, numeric arrays, records, JSON | Yes | Yes | Yes |
| File-backed imports | Explicit directory | At build time | No |
| Pure worker tasks | Yes | No | No |
| Loopback model calls | Explicit port | No | No |

This is a research toolchain, not a production sandbox or a verified compiler. The full compiler is written in Rust. Read the [security boundaries](SECURITY.md) before running someone else's code.

[Research notes](RESEARCH.md) · [Reproduce the tests](docs/guide.md#reproduce-the-evidence) · [Contributing and licensing](CONTRIBUTING.md)
