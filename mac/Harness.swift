import AppKit

extension Chat {
    func exercise() async {
        let args = CommandLine.arguments
        guard args.count == 3, ["fixture", "real"].contains(args[1]) else { exit(2) }
        let fixture = args[1] == "fixture"
        let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        support = root.appendingPathComponent(UUID().uuidString)
        func check(_ ok: Bool, _ label: String) {
            print(ok ? "PASS" : "FAIL", label, "|", status.stringValue)
            if !ok { cancel(); print(transcript.string); exit(1) }
        }
        func shot(_ name: String) {
            guard let view = window.contentView else { exit(1) }
            view.displayIfNeeded()
            guard let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { exit(1) }
            view.cacheDisplay(in: view.bounds, to: rep)
            guard let image = rep.representation(using: .png, properties: [:]) else { exit(1) }
            do { try image.write(to: root.appendingPathComponent(name + ".png")) } catch { print(error); exit(1) }
        }
        func wait(_ seconds: Double, _ done: () -> Bool) async {
            let deadline = Date().addingTimeInterval(seconds)
            while !done() && Date() < deadline { try? await Task.sleep(for: .milliseconds(15)) }
            if !done() { check(false, "timeout") }
        }
        check(window.isVisible && process == nil && history.state == .off, "idle, opt-in history")
        shot("idle")
        port.stringValue = "65536"
        draft.string = fixture ? "hello\n東京 $HOME" : "Write a short paragraph about the moon in four sentences."
        action.performClick(nil)
        check(process == nil && status.stringValue.contains("65535"), "invalid port rejected")
        port.stringValue = args[2]
        window.makeFirstResponder(draft)
        let shortcut = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: .command,
            timestamp: 0, windowNumber: window.windowNumber, context: nil, characters: "\r",
            charactersIgnoringModifiers: "\r", isARepeat: false, keyCode: 36)
        guard let shortcut else { exit(1) }
        NSApp.sendEvent(shortcut)
        check(process != nil && action.title == "Stop", "Command-Return sends")
        await wait(90) { status.stringValue == "Streaming…" || process == nil }
        check(process?.isRunning == true && (!fixture || transcript.string.hasSuffix("First ")), "visible output before CLI exit")
        let first = transcript.string
        shot("stream")
        await wait(90) { process == nil }
        check(status.stringValue == "Complete" && transcript.string.trimmingCharacters(in: .whitespacesAndNewlines) != first.trimmingCharacters(in: .whitespacesAndNewlines), "incremental reply")
        check(!FileManager.default.fileExists(atPath: support.path), "no history directory")
        shot("complete")
        if fixture {
            check(transcript.string.contains("First 東京 complete"), "split UTF-8 and exact stdin")
            window.setContentSize(window.contentMinSize)
            draft.string = "fail"
            action.performClick(nil)
            await wait(4) { process == nil }
            check(status.stringValue == "Failed" && transcript.string.contains("Fixture: local endpoint unavailable"), "visible stderr at minimum size")
            shot("failure")
            draft.string = "cancel"
            action.performClick(nil)
            await wait(4) { transcript.string.contains("Working") }
            action.performClick(nil)
            await wait(3) { process == nil }
            check(status.stringValue == "Stopped" && action.title == "Send", "cancel and recover")
            history.performClick(nil)
            draft.string = "save"
            action.performClick(nil)
            await wait(4) { process == nil }
            check(status.stringValue == "Complete" && transcript.string.contains("History enabled"), "CLI created history leaf")
            try? FileManager.default.removeItem(at: support)
        }
        print("PASS", args[1], "AppKit harness")
        exit(0)
    }
}
