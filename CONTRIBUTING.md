# Contributing to STARGATE

Start with a small issue containing a `.sg` example, expected behavior and the observed result. Do not include personal data. Follow [SECURITY.md](SECURITY.md) for vulnerabilities.

1. Use a focused branch. Discuss semantic changes before implementing them.
2. Add a failing regression test and a positive case. For execution changes compare the VM and native backend on their shared subset, including error paths.
3. Update SPEC.md when changing language behavior. Keep engineering warnings separate from hard rejections. Never replace an unknown verdict with success.
4. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --locked --offline --all-features`. For browser changes follow [web/README.md](web/README.md).
5. State which hardware and tools you tested, any gaps and how to revert. Do not commit generated binaries, build directories, credentials or personal paths.

Public visibility does not itself grant a redistribution license. Until licensing is settled, please send bug reports and design feedback rather than code contributions.
