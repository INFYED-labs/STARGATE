# SG1: a self-compiling STARGATE subset

This is a compiler written in the subset it compiles. It does **not** build the Rust compiler, implement all of STARGATE, or produce native executables. A Rust VM is the seed; a separate Node stack machine remains necessary to run SG1 bytecode.

From the repository root, with the v0.3 CLI in `target/release/stargate` and Node (tested with 26, no packages):

```sh
node bootstrap/test.mjs
```

An optional first argument selects a different seed executable. Each run writes fresh artifacts and a success-only `evidence.txt` under the printed `target/bootstrap-proof-*` directory. To reproduce just the fixed point and run an independent program:

```sh
set -eu
d=$(mktemp -d target/bootstrap-manual-XXXXXX)
s=bootstrap/compiler.sg
target/release/stargate run "$s" --data "$s" --out "$d/A.bc"
node bootstrap/vm.mjs "$d/A.bc" "$s" > "$d/B.bc"
node bootstrap/vm.mjs "$d/B.bc" "$s" > "$d/C.bc"
cmp "$d/A.bc" "$d/B.bc"
cmp "$d/B.bc" "$d/C.bc"
node bootstrap/vm.mjs "$d/C.bc" bootstrap/swap.sg > "$d/swap.bc"
node bootstrap/vm.mjs "$d/swap.bc"  # 2307
```

The last four Node invocations need no Rust executable. The VM loads only SG1 as code. Its optional second file is an opaque `data()` grant. Raw byte results go to stdout unchanged; integers use decimal plus LF. Use `--out` on the Rust side for byte results, not console text.

## What the experiment checks

`test.mjs` compares whole files, not just hashes. It compares C's output with the Rust-hosted SG compiler's output on separate sources. It also runs the original programs directly in Rust and compares with SG1 and independent expected results: simultaneous `next` swaps with a changed iteration count, raw reversal of empty and binary inputs, and a guarded arithmetic expression. Then it changes **the compiler** in a scratch copy: `==` emits the inequality opcode. C compiles that modified compiler; the result compiles the unchanged branch fixture, which now returns 17 instead of 42. The VM is unchanged. Negative checks cover malformed expressions, missing data, arithmetic traps, explicit failure, fuel, truncated bytecode and attempting to execute source as SG1. Fixed-point equality is evidence of reproducibility, not a correctness proof for arbitrary programs.

## Division of work and format

`compiler.sg` scans source bytes (`word`, `stringEnd`, `scan`), emits signatures and statements, and lowers expressions to postfix. `expr` saves a deferred call instruction and pending infix opcode on each nested frame. Commas flush an argument; closing parentheses flush the last operand and then emit the call. Parsing helpers return a two-byte big-endian source cursor followed by generated code. `module` strips the cursors and writes the module. No host frontend participates in B or C.

SG1 starts with ASCII `SG1`. Each opcode is one byte. `G` gate, `P` parameter, `L` load, `S` store, `C` call and `B` byte constant each carry a one-byte length then that many bytes. `I` carries an unsigned big-endian 16-bit immediate. `T Z` are true and false. Arithmetic uses `+ - * / %`; `= ! < > [ ]` mean equal, unequal, less, greater, less-or-equal, greater-or-equal. `?` tests a bit and skips a false arm through its terminal `R` return, `N` simultaneous parameter replacement or `F` failure. `E` ends a gate. The decoder indexes gates and pairs these structured branch boundaries. Calls consume the declared number of stack operands, left to right. `main` has no parameters.

## Deliberate limits

- Input contract: already valid, well-typed v0.3 single-file programs with earlier gates only, `int`, `bit`, `bytes`, immutable bindings, ordered guards, final `_`, `give`, nonempty `next`, numeric `fail`, and optional `! data`. The compiler erases types and effects. It is **not a validator**: invalid or unsupported source can trap, be accepted, or miscompile. No contracts, imports, other grants, arrays, records, linear types or floats.
- ASCII, no comments or escapes, printable byte literals up to 255 bytes, decimal literals 0–65535. Write `f(x)` without a gap before `(`. Use at most one infix operator per expression level or argument: `(a * b) + c`, not `a * b + c`. Runtime integers are checked signed 64-bit. Primitives: `data len at byte slice join contains parse decimal`.
- Six lookahead bytes leave at most 65530 source bytes; practical limits are lower. The Rust seed retains its own fuel, arena, work and view limits. Repeated joins copy prefixes. SG1 independently bounds files and byte values to 65536 bytes, gate entries to 100000, instructions to 5 million, selected byte work to 16 MiB, call depth to 128 beyond main and parameters to 128. Resource accounting is not identical to Rust. Use trusted files only; this demonstration is not a sandbox.
