// Test only. AppKit events in this window, no NSPasteboard access.
import AppKit

@MainActor
func exerciseKeys(_ window: NSWindow) {
    advance(window, step: 0, delay: 0.5, mayActivate: true)
}

// Copy only once the selection was actually composited. The caller
// forwards the first positive-alpha panel receipt, never a predicted time.
@MainActor
func selectionPresented(_ window: NSWindow) {
    advance(window, step: 2, delay: 0.1, mayActivate: false)
}

// Avoid silently losing a shortcut or reordering gestures when the host
// changes focus. One bounded reacquisition for the entire fixture.
@MainActor
private func advance(_ window: NSWindow, step: Int, delay: TimeInterval, mayActivate: Bool, attempts: Int = 20) {
    DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
        guard window.isVisible, let view = window.contentView else { return }
        guard NSApp.isActive && window.isKeyWindow else {
            if mayActivate {
                NSApp.activate(ignoringOtherApps: true)
                window.makeKeyAndOrderFront(nil)
            }
            guard attempts > 0 else { print("selection focus timeout step=\(step)"); return }
            advance(window, step: step, delay: 0.1, mayActivate: false, attempts: attempts - 1)
            return
        }
        if step == 2 || step == 4 {
            let key = step == 2 ? "c" : "v"
            guard let event = NSEvent.keyEvent(with: .keyDown, location: .zero,
                       modifierFlags: .command, timestamp: ProcessInfo.processInfo.systemUptime,
                       windowNumber: window.windowNumber, context: nil, characters: key,
                       charactersIgnoringModifiers: key, isARepeat: false, keyCode: step == 2 ? 8 : 9) else { return }
            window.sendFixtureEvent(event, shortcut: true)
        } else {
            let count = step == 1 ? 2 : 1
            let at = view.convert(NSPoint(x: view.bounds.width * 0.035,
                                          y: view.bounds.height * (step == 3 ? 0.475 : 0.528)), to: nil)
            for kind: NSEvent.EventType in [.leftMouseDown, .leftMouseUp] {
                guard let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                       timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                       context: nil, eventNumber: count, clickCount: count, pressure: 1) else { return }
                window.sendFixtureEvent(event)
            }
        }
        print("selection dispatched step=\(step)")
        if step < 4 && step != 1 {
            advance(window, step: step + 1, delay: [0.14, 0.61, 0.60, 0.45][step],
                    mayActivate: mayActivate, attempts: attempts)
        }
    }
}
