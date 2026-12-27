import AppKit

@MainActor
final class Chat: NSObject, NSApplicationDelegate {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 780, height: 670),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
    let port = NSTextField(string: "18765")
    let history = NSButton(checkboxWithTitle: "Save local history", target: nil, action: nil)
    let status = NSTextField(labelWithString: "Idle")
    let transcript = NSTextView()
    let draft = NSTextView()
    let action = NSButton(title: "Send", target: nil, action: nil)
    let intro = NSTextField(labelWithString: "Start a conversation")
    let hint = NSTextField(labelWithString: "Choose a port you trust. Nothing connects until you send.")
    var process: Process?
    private var stopping = false
    private var received = false
    private var diagnostic = ""
    var support = URL.applicationSupportDirectory.appendingPathComponent("STARGATE")

    func applicationDidFinishLaunching(_ notification: Notification) {
        window.title = "STARGATE"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = .black
        window.contentMinSize = NSSize(width: 546, height: 400)
        window.isReleasedWhenClosed = false
        guard let root = window.contentView else { return }
        let w = root.bounds.width, h = root.bounds.height
        func place(_ view: NSView, _ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat,
                   _ mask: NSView.AutoresizingMask = []) {
            view.frame = NSRect(x: x, y: y, width: width, height: height)
            view.autoresizingMask = mask
            root.addSubview(view)
        }
        func rule(_ y: CGFloat, _ mask: NSView.AutoresizingMask) {
            let v = NSView()
            v.wantsLayer = true
            v.layer?.backgroundColor = NSColor(white: 0.28, alpha: 1).cgColor
            place(v, 28, y, w - 56, 1, [.width, mask])
        }
        func editor(_ text: NSTextView, y: CGFloat, height: CGFloat, editable: Bool) {
            let scroll = NSScrollView()
            scroll.hasVerticalScroller = true
            scroll.autohidesScrollers = true
            scroll.drawsBackground = false
            place(scroll, 27, y, w - 54, height, editable ? [.width] : [.width, .height])
            text.frame = NSRect(origin: .zero, size: scroll.contentSize)
            text.autoresizingMask = [.width]
            text.isVerticallyResizable = true
            text.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
            text.textContainer?.containerSize = NSSize(width: scroll.contentSize.width, height: CGFloat.greatestFiniteMagnitude)
            text.textContainer?.widthTracksTextView = true
            text.isEditable = editable
            text.isRichText = !editable
            text.drawsBackground = false
            text.textColor = .white
            text.insertionPointColor = .white
            text.font = .systemFont(ofSize: 16)
            text.isAutomaticQuoteSubstitutionEnabled = false
            text.isAutomaticDashSubstitutionEnabled = false
            text.setAccessibilityLabel(editable ? "Message" : "Conversation")
            scroll.documentView = text
        }
        let brand = NSTextField(labelWithString: "S T A R G A T E")
        brand.font = .monospacedSystemFont(ofSize: 15, weight: .semibold)
        place(brand, 28, h - 43, 146, 24, [.minYMargin])
        let localhost = NSTextField(labelWithString: "127.0.0.1 :")
        localhost.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        place(localhost, w - 344, h - 42, 83, 21, [.minXMargin, .minYMargin])
        port.font = .monospacedSystemFont(ofSize: 13, weight: .medium)
        port.setAccessibilityLabel("Local port")
        place(port, w - 252, h - 43, 64, 24, [.minXMargin, .minYMargin])
        history.toolTip = "Allow the CLI to use and save history in Application Support/STARGATE/History. Turning off does not erase it."
        place(history, w - 164, h - 43, 148, 24, [.minXMargin, .minYMargin])
        rule(h - 63, .minYMargin)
        editor(transcript, y: 177, height: h - 256, editable: false)
        intro.font = .systemFont(ofSize: 26, weight: .medium)
        hint.textColor = .secondaryLabelColor
        for (label, offset) in [(intro, CGFloat(50)), (hint, CGFloat(20))] {
            label.alignment = .center
            place(label, 20, h/2 + offset, w - 40, 34, [.width, .minYMargin, .maxYMargin])
        }
        rule(159, .maxYMargin)
        let caption = NSTextField(labelWithString: "MESSAGE     /     ⌘ Return to send     ·     Esc to stop")
        caption.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
        caption.textColor = .secondaryLabelColor
        place(caption, 29, 126, w - 58, 18, [.width])
        editor(draft, y: 64, height: 55, editable: true)
        status.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        place(status, 29, 22, w - 170, 20, [.width])
        action.target = self
        action.action = #selector(toggle)
        action.isBordered = false
        action.wantsLayer = true
        action.layer?.backgroundColor = NSColor.white.cgColor
        action.contentTintColor = .black
        action.font = .systemFont(ofSize: 14, weight: .semibold)
        place(action, w - 128, 16, 100, 34, [.minXMargin])
        let bar = NSMenu()
        for name in ["STARGATE", "Edit", "Chat"] {
            let menu = NSMenu(title: name)
            bar.addItem(withTitle: name, action: nil, keyEquivalent: "").submenu = menu
            switch name {
            case "STARGATE":
                menu.addItem(withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
                menu.addItem(withTitle: "Quit STARGATE", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
            case "Edit":
                for (title, key) in [("Cut", "x"), ("Copy", "c"), ("Paste", "v"), ("Select All", "a")] {
                    menu.addItem(withTitle: title, action: NSSelectorFromString(title == "Select All" ? "selectAll:" : title.lowercased() + ":"), keyEquivalent: key)
                }
            default:
                menu.addItem(withTitle: "Send", action: #selector(send), keyEquivalent: "\r").target = self
                let stop = menu.addItem(withTitle: "Stop", action: #selector(cancel), keyEquivalent: "\u{1b}")
                stop.target = self
                stop.keyEquivalentModifierMask = []
            }
        }
        NSApp.mainMenu = bar
        window.center()
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(draft)
        NSApp.activate()
        #if HARNESS
        Task { await exercise() }
        #endif
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
    func applicationWillTerminate(_ notification: Notification) { cancel() }
    @objc func toggle() { process == nil ? send() : cancel() }
    @objc func cancel() {
        guard let process, !stopping else { return }
        stopping = true
        status.stringValue = "Stopping…"
        if process.isRunning { process.terminate() }
    }

    private func append(_ value: String, heading: Bool = false) {
        intro.isHidden = true
        hint.isHidden = true
        let font: NSFont = heading ? .monospacedSystemFont(ofSize: 12, weight: .semibold) : .systemFont(ofSize: 16)
        transcript.textStorage?.append(NSAttributedString(string: value, attributes: [
            .font: font, .foregroundColor: heading ? NSColor.lightGray : NSColor.white
        ]))
        transcript.scrollToEndOfDocument(nil)
    }

    @objc func send() {
        guard process == nil else { return }
        let message = draft.string
        guard !message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            status.stringValue = "Enter a message first."
            return
        }
        guard let number = UInt16(port.stringValue), number > 0 else {
            status.stringValue = "Port must be 1–65535."
            window.makeFirstResponder(port)
            return
        }
        let job = Process()
        job.executableURL = Bundle.main.url(forResource: "stargate", withExtension: nil)
        var args = ["chat", "--post", String(number)]
        let input = Pipe(), output = Pipe(), errors = Pipe()
        job.standardInput = input
        job.standardOutput = output
        job.standardError = errors
        do {
            guard job.executableURL != nil else { throw CocoaError(.fileNoSuchFile) }
            if history.state == .on {
                try FileManager.default.createDirectory(at: support, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
                args += ["--memory", support.appendingPathComponent("History").path]
            }
            job.arguments = args
            try job.run()
        } catch {
            status.stringValue = "Could not start"
            append("Failed: \(error.localizedDescription)\n\n")
            return
        }
        process = job
        received = false
        diagnostic = ""
        stopping = false
        port.isEnabled = false
        history.isEnabled = false
        action.title = "Stop"
        draft.string = ""
        window.makeFirstResponder(draft)
        append("YOU\n", heading: true)
        append(message + "\n\n")
        append("STARGATE\n", heading: true)
        status.stringValue = "Waiting for reply…"
        // A process can exit before either pipe has been drained. Finish only after both EOFs.
        let group = DispatchGroup()
        let queue = DispatchQueue.global(qos: .userInitiated)
        queue.async(group: group) {
            defer { try? input.fileHandleForWriting.close() }
            do { try input.fileHandleForWriting.write(contentsOf: Data(message.utf8)) }
            catch { DispatchQueue.main.async { self.diagnostic += "Could not send message. " } }
        }
        queue.async(group: group) {
            var data = Data()
            while true {
                let bytes = errors.fileHandleForReading.availableData
                if bytes.isEmpty { break }
                data.append(bytes.prefix(4096 - data.count))
            }
            let detail = String(decoding: data, as: UTF8.self)
            DispatchQueue.main.async { self.diagnostic += detail }
        }
        queue.async(group: group) {
            let reader = output.fileHandleForReading
            var pending = Data()
            while true {
                let bytes = reader.availableData
                if bytes.isEmpty { break }
                pending.append(bytes)
                // Retain only an incomplete trailing UTF-8 scalar between reads.
                let boundary = pending.lastIndex { $0 & 0xc0 != 0x80 } ?? pending.startIndex
                let end = String(data: pending.suffix(from: boundary), encoding: .utf8) == nil ? boundary : pending.endIndex
                let chunk = String(decoding: pending[..<end], as: UTF8.self)
                pending.removeSubrange(..<end)
                if !chunk.isEmpty { DispatchQueue.main.async { self.receive(chunk) } }
            }
            if !pending.isEmpty {
                let tail = String(decoding: pending, as: UTF8.self)
                DispatchQueue.main.async { self.receive(tail) }
            }
            job.waitUntilExit()
        }
        group.notify(queue: .main) { self.finish(job.terminationStatus) }
    }

    private func receive(_ chunk: String) {
        guard !stopping else { return }
        received = true
        status.stringValue = "Streaming…"
        append(chunk)
    }

    private func finish(_ code: Int32) {
        if stopping {
            status.stringValue = "Stopped"
            append("\nStopped", heading: true)
        } else if code != 0 || !received {
            status.stringValue = "Failed"
            let reason = diagnostic.isEmpty ? "No reply (exit \(code))" : diagnostic
            append("\nFailed: " + reason)
        } else {
            status.stringValue = "Complete"
        }
        append("\n\n")
        process = nil
        port.isEnabled = true
        history.isEnabled = true
        action.title = "Send"
    }
}

signal(SIGPIPE, SIG_IGN)
let app = NSApplication.shared
let chat = Chat()
app.setActivationPolicy(.regular)
app.delegate = chat
app.run()
