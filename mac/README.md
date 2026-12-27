# STARGATE for macOS

Native AppKit client. Requires a logged-in desktop, Swift 6 and Xcode Command Line Tools. Run from the repository root:

```sh
cargo build --release --locked --offline --workspace
bash mac/build.sh
open target/mac-app/STARGATE.app
```

The build ad-hoc signs a local app containing a copy of `target/release/stargate`. Quit and rebuild after updating the CLI. No installer, WebView, server launch, discovery or startup probe.

Choose the port of a **trusted, already-running** loopback model endpoint (default 18765). The endpoint sees your message. Return inserts a newline. Send with Command-Return or Send; cancel the CLI with Escape or Stop. Closing the window quits. Cancel cannot retract a request already received by the server.

Each send runs the bundled `stargate chat --post PORT`, writes the exact UTF-8 message to stdin and closes it. Stdout appears as it arrives. A failed exit shows stderr, not a successful reply. The visible transcript is not replayed as context by the UI.

**Save local history** defaults off. When enabled the UI creates only the parent and adds `--memory "$HOME/Library/Application Support/STARGATE/History"`. The CLI owns the final directory and history format. Turning it off omits this argument on subsequent sends; it doesn't erase saved data or control server logs.

## Desktop checks

```sh
bash mac/test.sh                  # isolated fixture, no endpoint required
bash mac/test.sh real 18765       # explicitly sends a test question via the release CLI
```

The test builds are separate from the normal app. `Harness.swift` exercises real AppKit controls and saves content-view PNGs under `target/mac-test-{fixture,real}/`. The fixture is a disposable Swift executable (`Fixture.swift`) exercising the process boundary, not a model. It checks arguments, stdin through EOF, delayed split UTF-8, failure, cancellation and opt-in history using a unique test directory. Real mode needs your running endpoint, leaves history off and requires visible partial output while the CLI is still running, followed by more text and exit zero. A very fast or buffered endpoint may fail this timing check; it does not prove streaming. Test screenshots may contain model output.
