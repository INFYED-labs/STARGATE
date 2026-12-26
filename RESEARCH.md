# STARGATE / Infyed Labs — design log 0

## ADR 0: constraints before notation
The unit of review is a change of state. A missing failure path, a duplicated resource, and an invalid update can all hide in otherwise well-typed code. HumanEval measures functional correctness of generated programs, not author intent or universal safety. Treat generated source like any other untrusted input. Information theory: an underspecified task leaves multiple programs consistent with the message. Shorter text cannot resolve absent information. Measure lexical tokens separately from tokenizer costs. Synthesis can search implementations, not infer which valid spec the owner meant. General termination and extensional equivalence are undecidable (halting problem/Rice); restrict analyses and return unknown.

Prior art read (selected passages, not a systematic review):
- [Dafny](https://dafny.org/dafny/OnlineTutorial/guide): pre/post and decreases; [F*](https://fstar-lang.org/tutorial/book/part1/part1_getting_off_the_ground.html): refinements. Hoare triples separate premise and conclusion. Dependent output indices can express stronger relationships but require equality reasoning. Start with Boolean predicates, not an implicit proof search.
- [Rust](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html): ownership. Affine permits dropping; linear requires exact consumption. Separation logic frames untouched disjoint state. Avoid alias reasoning initially by omitting pointers and requiring exact use on successful paths.
- [Koka](https://koka-lang.github.io/koka/doc/book.html): effect types and polymorphism. Algebraic handlers give extensibility but complicate continuation ownership. Use a closed effect set first. [WASI](https://docs.wasmtime.dev/security.html): authority comes from grants, not declarations.
- [CompCert](https://compcert.org/): verified compilation sets a higher bar than differential tests. Proof-carrying code would need an independent certificate checker. Do not trust agent-supplied verdicts. [HumanEval](https://arxiv.org/abs/2107.03374) motivates independent evaluation, not a measured STARGATE advantage.

## Candidates (engineering estimates, not benchmarks)
A. Typed imperative blocks + separate contracts and CFG. Familiar syntax, medium frontend, excellent SSA backend fit. Loops require recovering loop-carried dependencies and tracking ownership at joins. Straightforward debugging; proof costs grow with aliasing.
B. Total relations with dependent types + synthesis. Elegant input/output proofs; high elaborator and user proof cost, termination discipline, uncertain search latency and predictable performance only after extraction. Poor initial fit for I/O.
C. Ordered transition tables, immutable state tuple, typed operations and exit obligations. Moderate frontend; no arbitrary joins, natural loop headers, linear resources split only at terminal arms. Explicit state can be verbose. Potential register pressure on large tuples. Invariant checks cost per transition. Strong fit for local repair; poor fit for nested loops unless factored into calls.

Reject B for v0: do not make solver availability a prerequisite to running code. Compare A and C on a swap loop before picking. Test simultaneous updates and preservation of invariants. Hypothesis: a transition object eliminates stale obligation attachment, not that it is universally smaller or faster.

Naming hold: [Stargate data gateway](https://github.com/stargate/stargate) and [The Stargate Project](https://group.softbank/en/news/press/20250122) already use this name. No trademark, package or extension clearance. No publication.
