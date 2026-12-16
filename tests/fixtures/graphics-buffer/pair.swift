// Differential control. Events are local to this exact window, never posted
// to the desktop. The application owns the displayed text and increments.
import AppKit

@MainActor
func exercisePair(_ window: NSWindow, other: Bool) {
    guard CommandLine.arguments[3] == "Counter" else { return }
    scheduleClick(window, 0.6, remaining: other ? 3 : 2)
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
private func scheduleClick(_ window: NSWindow, _ delay: Double, remaining: Int = 1, retries: Int = 20) {
    DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
        guard NSApp.isActive, window.isKeyWindow, let view = window.contentView else {
            // Wait only before dispatch. Replaying a submitted gesture could
            // increment twice when the guest is slow.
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
        if remaining > 1 { scheduleClick(window, 0.5, remaining: remaining - 1, retries: retries) }
    }
}
