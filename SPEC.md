# STARGATE 0.1 — initial normative profile

ADR 1. Choose C provisionally. research/compare.rs: 289 swaps agree, missed side-table check caught at shared header. This is a fault injection, NOT intrinsic superiority over a CFG with a mandatory loop header. Revisit if state threading dominates edits. ADR 2. research/count.rs: explicit rules 18, prefix tree 16, point signature 12 tokens for increment. All permit linear parsing with suitable grammars. Prefix simplifies precedence but nests; point form hides parameter binding. Pick longest for explicit review boundaries. No human or model study yet. ADR 3. Use LLVM via installed clang (overflow intrinsics, mature optimizations, no Rust dependencies; https://llvm.org/docs/LangRef.html). Cranelift (https://cranelift.dev/) is attractive for interactive codegen but adds integration cost here. No head-to-head numbers.

```ebnf
program = gate+ ;
gate = 'gate' id '(' [param {',' param}] ')' '->' type ['!' 'input']
       ['enter' expr] ['hold' expr] ['leave' expr] '{' {id ':=' expr ';'} arm+ '}' ;
param = id ':' type ; type = 'int' | 'bit' | 'parcel' ;
arm = (expr | '_') '=>' ('give' expr | 'next' args | 'fail' number) ';' ;
args = '(' [expr {',' expr}] ')' ;
expr = sum [ ('=='|'!='|'<'|'>'|'<='|'>=') sum ] ;
sum = product {('+'|'-') product} ; product = atom {('*'|'/'|'%') atom} ;
atom = number | 'true' | 'false' | id [args] | '(' expr ')' ;
```
ASCII, longest punctuation first, ASCII whitespace and # through line end ignored. id begins letter, continues letters/digits/underscore. Keywords, builtins and result reserved. Unsigned decimal literals fit signed i64; subtract from zero for negatives. Operators left associative; parentheses override. Formatting convention: one gate per block, four spaces per row, space around infix, after commas and colons. One closed module per file, private gates except main() -> int. Only earlier gates callable; no imports, globals, recursive calls or shadowing. Gate names and local names use separate namespaces.

Semantics: a call creates fresh typed slots. Check enter once. At the common header consume one unit of shared execution fuel and check hold; evaluate inferred immutable bindings in order. Take the first true guard, with exactly one final `_`. Evaluate operands and arguments strictly left to right. `next` replaces the entire parameter tuple simultaneously and jumps to the header (not enter); `give` binds result then checks leave against FINAL parameters before returning. Carry original inputs explicitly if needed. `fail N` aborts the computation with a numeric diagnostic; no recovery in this profile. No partial observable guest writes. Predicates (including guards) are bit expressions without calls or parcel reads. Contracts see parameters only, plus result in leave. Trapping predicates abort, never count as success.

Arithmetic on int is checked; division truncates toward zero; zero divisor and MIN/-1 trap for both division and remainder. Ordering only on int, equality on equal scalar types. Scalars copy. `pack(int)` creates one linear parcel; `take(parcel)` consumes and returns its integer. Passing a parcel moves it, never copies. Each binding consumes its inputs once; all live parcels must move or be taken on each normal arm, including back edges. Failure discards the frame. No references, null, indexed memory, dynamic guest heap, threads or finalizers. `input()` returns a read-only integer granted by the host. A caller must declare any callee's effect. No inferred authority.

IR: a gate owns typed numbered slots, literal and primitive definitions, calls by resolved index, predicate checks, forward conditional skips, terminal failure, simultaneous back edge, and checked return. Slot types determine linearity. Elaboration consumes a live set before emitting transfers. Evaluation state = (gate, pc, slots, caller stack, fuel, grant). Header dominance attaches obligations to every re-entry. Preservation target: for entry P, invariant I and post Q, P implies I; each selected transition from I reestablishes I or fails; each successful exit satisfies Q. Runtime checks witness a single trace, not total correctness. Fuel exhaustion means unknown. No solver or verified translation implied.
