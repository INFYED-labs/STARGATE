# Security policy

This research version is not hardened for hostile code. Do not use it for sensitive workloads. For suspected security issues use GitHub’s private vulnerability reporting if enabled; otherwise open a minimal issue requesting a private contact channel, without reproduction details or sensitive data. Do not post credentials or user data.

## Playground

A disposable browser worker executes the Rust VM compiled to WebAssembly with no host imports. There is no compiler API server. Only theme selection is persisted. The page limits source size, transition count and worker lifetime; these are not formal memory guarantees. The host page is trusted, so do not paste confidential code or secrets.

## Trust boundary before external access
Adversary controls source and proposed edits. Owner controls compiler, invocation, numeric input, independent tests and acceptance criteria. Trust Rust stdlib, OS and, for native builds only, local clang/LLVM and linker. Protect host files, source integrity, CPU and input confidentiality. Never run an agent-supplied shell command as a guest operation. CLI source path is chosen by trusted operator, not guest. No guest file/network/process/device primitives or FFI. These require separate unforgeable host grants in any extension. No ambient environment access. Input is opt-in and observable in output; no information-flow security.

Invariant: all gates checked before evaluation, no silent wrap, no authority from declarations, no successful exit without its leave check. Bound source and syntax, gate depth and total transitions; fuel is not time or memory isolation. Compiler bugs, pathological compile cost, stack/resource exhaustion, side channels, backend defects and malicious host remain possible. Not a hostile-code sandbox. Use isolated OS process limits before untrusted use. Native build creates a fresh sg-build-PID directory in the operator’s trusted working directory and invokes /usr/bin/clang on program.ll. Existing paths cause rejection. Use a private directory to avoid concurrent file replacement. The proposal API emits a candidate to stdout without mutating the source. No agent write API. Keep owner specs outside agent write scope. Rollback: ignore candidate and rerun original; use a fresh directory for native output. No modifications outside this project required.
## Data grants

The trusted operator can pass a regular file with `--data` or text with `--text`, never both. The CLI follows filesystem links; use only operator-controlled paths, not guest-supplied names or directories writable by others. No path crosses into guest code. The data is not secret from the program or its output. The browser uses an independent text grant, never a local path. Treat the native argv reader in `src/argv.ll` as part of the trusted runtime. Capability checks do not protect a user who runs untrusted native binaries.
### 0.3 local host boundaries
`--clock` discloses one time snapshot. `--out` is a trusted host routing decision, not authority to open arbitrary guest paths. Use a trusted directory: create_new refuses an existing final component including symlinks but does not sandbox parent directories. A write failure can leave partial output. Treat raw bytes as untrusted. No network, ambient clock or filesystem access was added to the VM.
