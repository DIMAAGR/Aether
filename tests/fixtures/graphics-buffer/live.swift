// One shot only. The host passes a private copy of an Android RGBX frame.
import AppKit
import QuartzCore

@main
struct VisualPreview {
    @MainActor static func main() throws {
        let args = CommandLine.arguments
        guard args.count == 5, let width = Int(args[2]), let height = Int(args[3]),
              let stride = Int(args[4]), (1...8192).contains(width), (1...8192).contains(height),
              stride == ((width + 3) & ~3) else { throw MacSurface.Failure.invalidBuffer }
        let count = stride * height * 4
        // The broker closes stdin after this one copy. Reject trailing bytes.
        let pixels = FileHandle.standardInput.readData(ofLength: count + 1)
        guard pixels.count == count else { throw MacSurface.Failure.invalidBuffer }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let surface = MacSurface()
        defer { surface.revoke() }
        let title = "Aether · \(CommandLine.arguments[1]) (APK)"
        try surface.submit(pixels, width: width, height: height, stride: stride,
                           opaque: true, scale: 4, title: title)
        guard let window = app.windows.first(where: { $0.title == title }) else {
            throw MacSurface.Failure.unavailable
        }
        window.styleMask.insert(.closable)
        window.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        window.level = .floating
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
        window.displayIfNeeded()
        app.updateWindows()
        CATransaction.flush()
        let deadline = Date().addingTimeInterval(3)
        while !surface.visible && Date() < deadline {
            if let event = app.nextEvent(matching: .any, until: deadline, inMode: .default, dequeue: true) {
                app.sendEvent(event)
            }
        }
        guard surface.visible else { throw MacSurface.Failure.unavailable }
        print("window=\(window.windowNumber) source=APK RGBX=\(width)x\(height)")
        fflush(stdout)
        let end = Date().addingTimeInterval(12)
        while window.isVisible && Date() < end {
            guard let event = app.nextEvent(matching: .any, until: end, inMode: .default, dequeue: true) else { break }
            if event.type == .keyDown && (event.keyCode == 53 ||
                (event.modifierFlags.contains(.command) && event.charactersIgnoringModifiers == "w")) {
                break
            }
            app.sendEvent(event)
        }
        surface.revoke()
        guard !surface.visible else { throw MacSurface.Failure.unavailable }
        print("revoked")
    }
}
