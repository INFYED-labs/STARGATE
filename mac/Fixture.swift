// Test-only process. Never reads the network or the user's history.
import Foundation

func fail(_ reason: String) -> Never {
    FileHandle.standardError.write(Data(reason.utf8))
    exit(7)
}
let arguments = Array(CommandLine.arguments.dropFirst())
let input = String(decoding: FileHandle.standardInput.readDataToEndOfFile(), as: UTF8.self)
guard arguments.prefix(3) == ["chat", "--post", "19234"] else { fail("Bad port or command") }
if input == "save" {
    guard arguments.count == 5, arguments[3] == "--memory", arguments[4].hasSuffix("/History") else { fail("Expected history") }
    try FileManager.default.createDirectory(atPath: arguments[4], withIntermediateDirectories: false)
    print("History enabled")
    exit(0)
}
guard arguments.count == 3 else { fail("Unexpected history") }
switch input {
case "fail": fail("Fixture: local endpoint unavailable")
case "cancel": print("Working"); fflush(nil); sleep(15)
case "hello\n東京 $HOME":
    let out = FileHandle.standardOutput
    out.write(Data("First ".utf8) + Data([0xe6]))
    usleep(700_000)
    out.write(Data([0x9d, 0xb1]) + Data("京 complete".utf8))
default: fail("Wrong stdin")
}
