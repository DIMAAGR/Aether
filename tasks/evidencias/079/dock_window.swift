
// Same-file extension for private state in the standalone window checks.
@main
enum DockWindowCheck {
    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let controller = AndroidWindow()
        controller.checkDock()
        withExtendedLifetime(controller) { app.run() }
    }
}

extension AndroidWindow {
    fileprivate func checkDock() {
        let external = CommandLine.arguments.last == "launcher"
        let pipe = external ? nil : Pipe()
        if let pipe {
            precondition(dup2(pipe.fileHandleForReading.fileDescriptor, STDIN_FILENO) >= 0)
        }
        let writer = pipe?.fileHandleForWriting
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 280, height: 120),
                         styleMask: [.titled, .miniaturizable, .closable], backing: .buffered, defer: false)
        w.title = "Aether · Dock fixture"
        window = w
        let value = NSTextField(labelWithString: "7 + 8 = 15")
        w.contentView?.addSubview(value)
        observeDock()
        showWindow(w)
        let id = w.windowNumber
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
            w.miniaturize(nil)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
            guard w.isMiniaturized else { exit(2) }
            if let writer {
                try! writer.write(contentsOf: Data([1, 1]))
            } else {
                try! Data([1]).write(to: URL(fileURLWithPath: "minimized"))
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) {
            guard self.window === w, w.windowNumber == id, !w.isMiniaturized, w.isVisible,
                  w.isKeyWindow, value.stringValue == "7 + 8 = 15" else { exit(3) }
            print("Restored same window, focus and fixture value")
            w.miniaturize(nil)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 3.5) {
            guard w.isMiniaturized else { exit(4) }
            if let writer {
                try! writer.close()
            } else {
                try! Data([1]).write(to: URL(fileURLWithPath: "restored"))
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 4.0) {
            guard self.closeDeferred, !self.closing else { exit(5) }
            print("EOF deferred on minimized window before first frame")
            if external { try! Data([1]).write(to: URL(fileURLWithPath: "eof")) }
            exit(0)
        }
    }
}
