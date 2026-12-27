# STARGATE 0.2.0-rc.1 — initial normative profile

ADR 1. Choose C provisionally. research/compare.rs: 289 swaps agree, missed side-table check caught at shared header. This is a fault injection, NOT intrinsic superiority over a CFG with a mandatory loop header. Revisit if state threading dominates edits. ADR 2. research/count.rs: explicit rules 18, prefix tree 16, point signature 12 tokens for increment. All permit linear parsing with suitable grammars. Prefix simplifies precedence but nests; point form hides parameter binding. Pick longest for explicit review boundaries. No human or model study yet. ADR 3. Use LLVM via installed clang (overflow intrinsics, mature optimizations, no Rust dependencies; https://llvm.org/docs/LangRef.html). Cranelift (https://cranelift.dev/) is attractive for interactive codegen but adds integration cost here. No head-to-head numbers.

```ebnf
program = gate+ ;
gate = 'gate' id '(' [param {',' param}] ')' '->' type {'!' ('input' | 'data')}
       ['enter' expr] ['hold' expr] ['leave' expr] '{' {id ':=' expr ';'} arm+ '}' ;
param = id ':' type ; type = 'int' | 'bit' | 'parcel' | 'bytes' ;
arm = (expr | '_') '=>' ('give' expr | 'next' args | 'fail' number) ';' ;
args = '(' [expr {',' expr}] ')' ;
expr = sum [ ('=='|'!='|'<'|'>'|'<='|'>=') sum ] ;
sum = product {('+'|'-') product} ; product = atom {('*'|'/'|'%') atom} ;
atom = literal | number | 'true' | 'false' | id [args] | '(' expr ')' ;
```
ASCII, longest punctuation first, ASCII whitespace and # through line end ignored. id begins letter, continues letters/digits/underscore. Keywords, builtins and result reserved. Unsigned decimal literals fit signed i64; subtract from zero for negatives. Operators left associative; parentheses override. Formatting convention: one gate per block, four spaces per row, space around infix, after commas and colons. One closed module per file, private gates except main() -> int or main() -> bytes. Only earlier gates callable; no imports, globals, recursive calls or shadowing. Gate names and local names use separate namespaces.

Semantics: a call creates fresh typed slots. Check enter once. At the common header consume one unit of shared execution fuel and check hold; evaluate inferred immutable bindings in order. Take the first true guard, with exactly one final `_`. Evaluate operands and arguments strictly left to right. `next` replaces the entire parameter tuple simultaneously and jumps to the header (not enter); `give` binds result then checks leave against FINAL parameters before returning. Carry original inputs explicitly if needed. `fail N` aborts the computation with a numeric diagnostic; no recovery in this profile. No partial observable guest writes. Predicates (including guards) are bit expressions without user gate calls, grant reads or parcel operations; pure byte primitives are allowed. Contracts see parameters only, plus result in leave. Trapping predicates abort, never count as success.

Arithmetic on int is checked; division truncates toward zero; zero divisor and MIN/-1 trap for both division and remainder. Ordering only on int, equality on equal scalar types. Scalars copy. `pack(int)` creates one linear parcel; `take(parcel)` consumes and returns its integer. Passing a parcel moves it, never copies. Each binding consumes its inputs once; all live parcels must move or be taken on each normal arm, including back edges. Failure discards the frame. No references, null, arbitrary memory access, guest-managed heap, threads or finalizers. `input()` returns a read-only integer granted by the host. A caller must declare any callee's effect. No inferred authority.

IR: a gate owns typed numbered slots, literal and primitive definitions, calls by resolved index, predicate checks, forward conditional skips, terminal failure, simultaneous back edge, and checked return. Slot types determine linearity. Elaboration consumes a live set before emitting transfers. Evaluation state = (gate, pc, slots, caller stack, fuel, grant). Header dominance attaches obligations to every re-entry. Preservation target: for entry P, invariant I and post Q, P implies I; each selected transition from I reestablishes I or fails; each successful exit satisfies Q. Runtime checks witness a single trace, not total correctness. Fuel exhaustion means unknown. No solver or verified translation implied.
## Byte operations (VM and WebAssembly)

`literal` is printable ASCII in double quotes with escapes `\n`, `\r`, `\t`, `\\` and `\"`; max 4096 source bytes including quotes. `#` inside is data. Byte values are immutable; equality compares contents. Both effects can be declared once each in either order. `data()` requires `! data` and a host grant, independent of `! input`. Empty and absent grants differ. `sweep` supplies only numeric input. The following names are reserved as gate names; locals have their own namespace.

| Expression | Result |
|---|---|
| `len(s)` | byte count as int |
| `at(s,i)` | unsigned byte as int, 0-based |
| `slice(s,l,h)` | byte view, l inclusive, h exclusive |
| `join(s,t)` | concatenated bytes |
| `byte(i)` | one byte, 0 through 255 |
| `trim(s)` | strip ASCII whitespace at both ends (Rust trim_ascii) |
| `decimal(i)` | signed decimal bytes |
| `parse(s)` | signed i64 from ASCII decimal, optional sign, no whitespace |

Invalid ranges, conversions or indices trap. Each run owns a 4 MiB byte arena, 131072 view slots, and at most 65536 bytes per value. Slices and trim share storage. Joins and literals consume storage until the run ends; repeated concatenation can exhaust the arena. A separate work counter (16777216 units, shared across a sweep) charges byte operations and scan/copy costs. Budget exhaustion is unknown, not proof of nontermination. The Rust `evaluate` API returns numbers or raw bytes; text hosts require UTF-8. The CLI rejects control characters other than tabs and LF and adds a final newline. Native CLI uses `llvm_cli` and accepts one signed decimal argument for `! input` entry points. `llvm` remains the pure API. Byte modules are not silently interpreted by native builds.
## 0.3.0-dev addendum (supersedes conflicting 0.2 clauses)

- Type alternatives: `ints`, `floats`, `f64`. A decimal atom is one or more decimal digits, dot, one or more digits. Negative numbers use subtraction. `main` may also return f64. No implicit conversions. `real(int)` rounds to binary64; `trunc(f64)` rounds towards zero then traps on nonfinite or out-of-i64-range input. `+ - * / %` and comparisons use Rust binary64 semantics including NaNs and infinities, not checked integer semantics. No integer constant folding on float operands. `abs`, `sqrt`, `pow`, `min`, `max` use Rust f64 methods; no cross-platform bit identity promised for transcendentals. `format(f64)` returns display bytes.
- `ints(...)` and `floats(...)` accept zero or more int or f64 elements respectively. `len(a)` counts elements. `get(a,i)` reads a zero-based integer index. `set(a,i,v)`, `push(a,v)` and `pop(a)` return new arrays; pop removes the last element. Invalid indices and empty pop trap. Iterate via `next` as in rank.sg. No array equality, handle casts or external references. Builtin names cannot be used as gate names.
- Snapshot copies preserve previous bindings and permit reads in contracts without mutable aliases. This is not in-place mutation. Updates cost O(n); repeated push costs quadratic work and storage. Arena retained until trace ends: 65536 arrays, 65536 elements per value, 524288 total stored cells; numeric primitives also charge the shared work counter. Exhaustion yields unknown. Native backend rejects modules using new types or clock rather than silently changing execution mode.
- `! clock` propagates like `! input`; `clock()` requires it, is forbidden in predicates, and returns a single signed Unix millisecond snapshot supplied by CLI `--clock` or Rust `evaluate_at`. Not available in browser. `run --out NEW_FILE` routes a successful bytes result directly to a host-chosen new file, without newline or console filtering. No guest path operations. `--data` remains read-only.
- CLI: put `--json` immediately after the path for `inspect` and `verify`. Verification checks one execution only, never a proof. Pass on stdout, fail or unknown on stderr (missing grants and exhausted budgets unknown). `modify FILE --json '["gate.binding","expression"]'` supports optional `--input` and `--text`; exactly two printable ASCII JSON strings, escapes limited to quote, slash and backslash. It recompiles a candidate, protects binding types and clauses, checks one trace and emits the candidate source, never writes. IDs last until rename. No incremental verifier, no guarantee that the edited node was executed.
- `bench`: mean frontend time over 100 compilations, mean VM and Rust reference call time over 10000 iterations after 1000 comparisons per case. Numeric Rust references use the same math library. Not an independent floating-point validation, native comparison or statistical study. Push timings are single samples.
