// Test only. AppKit events in this window, no NSPasteboard access.
import AppKit

@MainActor
func exerciseKeys(_ window: NSWindow) {
    for (time, y, count) in [(0.50, 0.528, 1), (0.64, 0.528, 2), (1.85, 0.475, 1)] {
        DispatchQueue.main.asyncAfter(deadline: .now() + time) {
            guard window.isKeyWindow, let view = window.contentView else { return }
            let at = view.convert(NSPoint(x: view.bounds.width * 0.035, y: view.bounds.height * y), to: nil)
            for kind: NSEvent.EventType in [.leftMouseDown, .leftMouseUp] {
                guard let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                       timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                       context: nil, eventNumber: count, clickCount: count, pressure: 1) else { return }
                window.sendFixtureEvent(event)
            }
        }
    }
    for (time, key, code) in [(1.25, "c", UInt16(8)), (2.3, "v", UInt16(9))] {
        DispatchQueue.main.asyncAfter(deadline: .now() + time) {
            guard window.isKeyWindow,
                let event = NSEvent.keyEvent(with: .keyDown, location: .zero,
                       modifierFlags: .command, timestamp: ProcessInfo.processInfo.systemUptime,
                       windowNumber: window.windowNumber, context: nil, characters: key,
                       charactersIgnoringModifiers: key, isARepeat: false, keyCode: code) else { return }
            window.sendFixtureEvent(event, shortcut: true)
        }
    }
}
