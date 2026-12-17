// Differential control. Events are local to this exact window, never posted
// to the desktop. The application owns the displayed text and increments.
import AppKit

@MainActor
func exercisePair(_ window: NSWindow, other: Bool) {
    guard CommandLine.arguments[3] == "Counter" else { return }
    // A slow activation or a previous probe exiting may move the key
    // window between the first drawable and the first local event.
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
        if !NSApp.isActive || !window.isKeyWindow {
            NSApp.activate(ignoringOtherApps: true)
            window.makeKeyAndOrderFront(nil)
        }
        scheduleClick(window, 0.15, remaining: other ? 3 : 2)
    }
    if !other { PairBarrier.arm(window) }
}

// Only the test coordinator, after reaping B, creates the marker inside
// A's private log directory. Never send a real desktop click.
@MainActor
private enum PairBarrier {
    static var watch: DispatchSourceFileSystemObject?

    static func arm(_ window: NSWindow) {
        let folder = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent()
        let fd = open(folder.path, O_EVTONLY | O_CLOEXEC | O_DIRECTORY | O_NOFOLLOW)
        guard fd >= 0 else { return }
        let source = DispatchSource.makeFileSystemObjectSource(fileDescriptor: fd, eventMask: .write, queue: .main)
        watch = source
        source.setCancelHandler { close(fd) }
        source.setEventHandler { [weak window] in
            guard let window, let active = watch,
                  FileManager.default.fileExists(atPath: folder.appendingPathComponent("peer-ended").path)
                  else { return }
            watch = nil
            active.cancel()
            print("pair peer ended")
            NSApp.activate(ignoringOtherApps: true)
            window.makeKeyAndOrderFront(nil)
            awaitKey(window, until: ProcessInfo.processInfo.systemUptime + 3)
        }
        source.resume()
    }
}

// Activation is asynchronous. Never synthesize input to a background view.
@MainActor
private func awaitKey(_ window: NSWindow, until deadline: TimeInterval) {
    if NSApp.isActive && window.isKeyWindow {
        print("pair focus confirmed")
        scheduleClick(window, 0.25)
    } else if ProcessInfo.processInfo.systemUptime < deadline {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { awaitKey(window, until: deadline) }
    } else {
        print("pair focus timed out")
    }
}

@MainActor
private func scheduleClick(_ window: NSWindow, _ delay: Double, remaining: Int = 1, retries: Int = 20) {
    DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
        guard NSApp.isActive, window.isKeyWindow, let view = window.contentView else {
            // Wait only before dispatch. Replaying a submitted gesture could
            // increment twice when the guest is slow.
            if retries == 10 && window.isVisible {
                NSApp.activate(ignoringOtherApps: true)
                window.makeKeyAndOrderFront(nil)
            }
            if retries > 0 {
                scheduleClick(window, 0.1, remaining: remaining, retries: retries - 1)
            } else {
                print("pair lost focus before click remaining=\(remaining)")
            }
            return
        }
        for kind: NSEvent.EventType in [.leftMouseDown, .leftMouseUp] {
            let at = view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.height * 0.475), to: nil)
            guard let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                       timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                       context: nil, eventNumber: 1, clickCount: 1, pressure: 1) else { return }
            window.sendFixtureEvent(event)
        }
        print("pair click dispatched remaining=\(remaining - 1)")
        if remaining == 1 && CommandLine.arguments[5] == "A" && PairBarrier.watch == nil {
            DispatchQueue.main.asyncAfter(deadline: .now() + 5) { window.performClose(nil) }
        }
        // The next gesture has its own focus budget. A previous activation
        // may have consumed the only retry that makes this window key.
        // Keep the original window deadline and never replay a sent click.
        if remaining > 1 { scheduleClick(window, 1.5, remaining: remaining - 1) }
    }
}
