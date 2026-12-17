// Window, input and text of one process, for gui.py. Events go to the process
// and never to the window under the cursor of the person using the Mac.
//   drive window PID | front PID | click PID X Y | key PID CODE [cmd] | type PID TEXT
//   drive shot PID FILE | read FILE
import AppKit
import Vision

func fail(_ text: String) -> Never {
    FileHandle.standardError.write(Data((text + "\n").utf8))
    exit(1)
}
func window(_ pid: pid_t) -> (id: Int, frame: CGRect) {
    let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
    let found = all.filter { $0["kCGWindowOwnerPID"] as? pid_t == pid && $0["kCGWindowLayer"] as? Int == 0 }
        .map { ($0["kCGWindowNumber"] as! Int, CGRect(dictionaryRepresentation: $0["kCGWindowBounds"] as! CFDictionary)!) }
        .max { $0.1.width * $0.1.height < $1.1.width * $1.1.height }
    guard let w = found, w.1.width > 600 else { fail("no window") }
    return w
}
func key(_ pid: pid_t, _ code: CGKeyCode, _ flags: CGEventFlags, _ text: String? = nil) {
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!
        e.flags = flags
        if let text { let u = Array(text.utf16); e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: u) }
        e.postToPid(pid)
        usleep(15_000)
    }
}

let a = CommandLine.arguments
guard a.count > 2 else { fail("usage: drive COMMAND ARGUMENTS") }
let pid = pid_t(a[2]) ?? 0
switch a[1] {
case "window":
    let w = window(pid)
    print(w.id, Int(w.frame.minX), Int(w.frame.minY), Int(w.frame.width), Int(w.frame.height))
case "click":
    let w = window(pid)
    let (x, y) = (Double(a[3])!, Double(a[4])!)
    let screen = NSScreen.screens[0].frame.height
    for type in [NSEvent.EventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
        // With the window number in the event, the point is read inside that
        // window and the real cursor never moves.
        let e = NSEvent.mouseEvent(
            with: type, location: NSPoint(x: x, y: screen - y), modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: w.id, context: nil,
            eventNumber: 1, clickCount: 1, pressure: 1)!.cgEvent!
        e.setIntegerValueField(.mouseEventWindowUnderMousePointer, value: Int64(w.id))
        e.setIntegerValueField(.mouseEventWindowUnderMousePointerThatCanHandleThisEvent, value: Int64(w.id))
        e.postToPid(pid)
        usleep(40_000)
    }
case "front":
    NSRunningApplication(processIdentifier: pid)?.activate()
case "key":
    key(pid, CGKeyCode(a[3])!, a.contains("cmd") ? .maskCommand : [])
case "type":
    for c in a[3] { key(pid, 0, [], String(c)) }
case "shot":
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    p.arguments = ["-x", "-o", "-l\(window(pid).id)", a[3]]
    try! p.run()
    p.waitUntilExit()
    exit(p.terminationStatus)
case "read":
    guard let image = NSImage(contentsOfFile: a[2])?.cgImage(forProposedRect: nil, context: nil, hints: nil) else { fail("no image") }
    func text(_ area: CGRect) -> [[String: Any]] {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.usesLanguageCorrection = false
        request.regionOfInterest = area
        try! VNImageRequestHandler(cgImage: image).perform([request])
        return (request.results ?? []).compactMap { r in
            guard let t = r.topCandidates(1).first else { return nil }
            let b = r.boundingBox
            return [
                "text": t.string, "x": area.minX + b.midX * area.width,
                "y": 1 - (area.minY + b.midY * area.height), "w": b.width * area.width,
            ]
        }
    }
    var lines = text(CGRect(x: 0, y: 0, width: 1, height: 1))
    if lines.count < 40 {
        // The recogniser can miss everything on an almost empty screen.
        lines += text(CGRect(x: 0, y: 0, width: 0.165, height: 1))
        lines += text(CGRect(x: 0.16, y: 0.9, width: 0.84, height: 0.1))
        for y in [0.0, 0.23, 0.46, 0.69] {
            for x in [0.16, 0.44, 0.72] { lines += text(CGRect(x: x, y: y, width: 0.28, height: 0.25)) }
        }
    }
    print(String(data: try! JSONSerialization.data(withJSONObject: lines), encoding: .utf8)!)
default:
    fail("unknown command \(a[1])")
}
