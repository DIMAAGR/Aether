// Differential control. Events are local to this exact window, never posted
// to the desktop. The application owns the displayed text and increments.
import AppKit

@MainActor
func exercisePair(_ window: NSWindow, other: Bool) {
    guard CommandLine.arguments[3] == "Counter" else { return }
    let clicks = other ? [0.6,1.1,1.6] : [0.6,1.1]
    for time in clicks { scheduleClick(window, time) }
    if !other {
        let delay = Double(CommandLine.arguments[4])! - 5
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
            NSApp.activate(ignoringOtherApps: true)
            window.makeKeyAndOrderFront(nil)
            awaitKey(window, until: ProcessInfo.processInfo.systemUptime + 3)
        }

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
private func scheduleClick(_ window: NSWindow, _ delay: Double) {
    DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
        guard window.isKeyWindow, let view = window.contentView else { return }
        for kind: NSEvent.EventType in [.leftMouseDown, .leftMouseUp] {
            let at = view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.height * 0.475), to: nil)
            guard let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                       timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                       context: nil, eventNumber: 1, clickCount: 1, pressure: 1) else { return }
            window.sendFixtureEvent(event)
        }
    }
}
