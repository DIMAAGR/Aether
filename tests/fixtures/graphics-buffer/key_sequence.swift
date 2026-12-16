// Local, in-process AppKit input control. No system-wide events, no window
// lookup and no direct calls to the APK or the transport.
import AppKit

@MainActor
func exerciseKeys(_ window: NSWindow) {
    for (time, y) in [(0.4, 0.528), (1.1, 0.475)] {
    DispatchQueue.main.asyncAfter(deadline: .now() + time) {
        guard window.isKeyWindow, let view = window.contentView else { return }
        for kind: NSEvent.EventType in [.leftMouseDown,.leftMouseUp] {
            let at = view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.height * y), to: nil)
            guard let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [],
                         timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                         context: nil, eventNumber: 1, clickCount: 1, pressure: 1) else { return }
            window.sendFixtureEvent(event)
        }
    }
    }
    let input: [(UInt16, String)] = [(0,"a"),(45,"n"),(2,"d"),(15,"r"),(31,"o"),(34,"i"),(2,"d"),(18,"!"),(41,";"),(39,"'"),(39,"\""),(123,"\u{f702}")]
    for (index, pair) in input.enumerated() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5 + Double(index) * 0.14) {
            guard window.isKeyWindow else { return }
            for kind: NSEvent.EventType in [.keyDown,.keyUp] {
                guard let event = NSEvent.keyEvent(with: kind, location: .zero,
                        modifierFlags: (pair.0 == 123 || pair.1 == "!" || pair.1 == "\"") ? .shift : [], timestamp: ProcessInfo.processInfo.systemUptime,
                        windowNumber: window.windowNumber, context: nil, characters: pair.1,
                        charactersIgnoringModifiers: pair.1, isARepeat: false, keyCode: pair.0) else {return}
                window.sendFixtureEvent(event)
            }
        }
    }
}
