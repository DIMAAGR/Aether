// Local events only. Never retry a key already sent or type into another app.
import AppKit

@MainActor
func exerciseKeys(_ window: NSWindow, capture: @escaping @MainActor () -> Void) {
    let input: [(UInt16, String)] = [(0,"a"),(45,"n"),(2,"d"),(15,"r"),(31,"o"),(34,"i"),(2,"d"),(18,"!"),(41,";"),(39,"'"),(39,"\""),(123,"\u{f702}")]
    @MainActor func advance(_ step: Int, after delay: Double, activate: Bool, attempts: Int = 25) {
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
            guard window.isVisible, let view = window.contentView else { return }
            guard window.isKeyWindow && NSApp.isActive else {
                guard attempts > 0 else { print("keyboard focus timeout step=\(step)"); return }
                if activate {
                    NSApp.activate(ignoringOtherApps: true)
                    window.makeKeyAndOrderFront(nil)
                }
                advance(step, after: 0.1, activate: false, attempts: attempts-1)
                return
            }
            if step < 2 {
                let y = view.bounds.height * (step == 0 ? 0.528 : 0.475)
                let point = view.convert(NSPoint(x: view.bounds.midX, y: y), to: nil)
                for kind: NSEvent.EventType in [.leftMouseDown,.leftMouseUp] {
                    guard let event = NSEvent.mouseEvent(with: kind, location: point, modifierFlags: [],
                        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                        context: nil, eventNumber: 1, clickCount: 1, pressure: 1) else { return }
                    window.sendFixtureEvent(event)
                }
            } else {
                let (code, text) = input[step-2]
                if step == 9 { capture() }
                for kind: NSEvent.EventType in [.keyDown,.keyUp] {
                    guard let event = NSEvent.keyEvent(with: kind, location: .zero,
                        modifierFlags: (code == 123 || text == "!" || text == "\"") ? .shift : [],
                        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                        context: nil, characters: text, charactersIgnoringModifiers: text,
                        isARepeat: false, keyCode: code) else { return }
                    window.sendFixtureEvent(event)
                }
            }
            if step < input.count + 1 {
                let pause = step == 8 ? 1.4 : (step < 2 ? 0.7 : 0.2)
                advance(step+1, after: pause, activate: activate)
            }
        }
    }
    advance(0, after: 0.4, activate: true)
}
