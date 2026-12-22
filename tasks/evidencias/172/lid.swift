// Cover the presenter's window with one opaque window until killed.
// Uses only the public window list (bounds and owner PID), no capture.
import AppKit

@main
enum Lid {
    @MainActor static func main() {
        let known = Set(presenters().map(\.id))
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        var lid: NSWindow?
        let delay = Double(CommandLine.arguments[1])!
        print("lid ready"); fflush(stdout)
        Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { timer in
            MainActor.assumeIsolated {
                guard lid == nil, let target = presenters().first(where: { !known.contains($0.id) }) else { return }
                timer.invalidate()
                DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
                    let top = NSScreen.screens[0].frame.maxY
                    let b = target.bounds
                    let w = NSWindow(contentRect: NSRect(x: b.minX, y: top - b.maxY, width: b.width, height: b.height)
                                        .insetBy(dx: -80, dy: -80),
                                     styleMask: [.borderless], backing: .buffered, defer: false)
                    w.isOpaque = true
                    w.backgroundColor = .darkGray
                    w.level = .floating
                    w.orderFrontRegardless()
                    lid = w
                    print("covered window=\(target.id)"); fflush(stdout)
                }
            }
        }
        app.run()
    }

    static func presenters() -> [(id: Int, bounds: CGRect)] {
        let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
        return all.compactMap { info in
            guard let owner = info[kCGWindowOwnerName as String] as? String,
                  // The presenter, and the one that runs a script in audit builds.
                  ["aether-window", "app-script"].contains(owner),
                  info[kCGWindowLayer as String] as? Int == 0,
                  let id = info[kCGWindowNumber as String] as? Int,
                  let raw = info[kCGWindowBounds as String] as? NSDictionary,
                  let bounds = CGRect(dictionaryRepresentation: raw), bounds.height > 100 else { return nil }
            return (id, bounds)
        }
    }
}
