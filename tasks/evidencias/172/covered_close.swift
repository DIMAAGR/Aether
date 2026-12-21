// Same-file extension for private state in the standalone window checks.
// A second opaque window really covers the presenter's. No app, no Metal.
@main
enum CoveredCloseCheck {
    @MainActor static func main() {
        if CommandLine.arguments.count == 1 {
            var pair = [Int32](repeating: -1, count: 2)
            precondition(socketpair(AF_UNIX, SOCK_STREAM, 0, &pair) == 0)
            let args = [CommandLine.arguments[0], "\(pair[0])", "1", "Covered", "0", "\(pair[1])"]
            var argv: [UnsafeMutablePointer<CChar>?] = args.map { strdup($0) } + [nil]
            execv(args[0], &argv)
            exit(9)
        }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let controller = AndroidWindow()
        controller.checkCovered(peer: Int32(CommandLine.arguments[5])!)
        withExtendedLifetime(controller) { app.run() }
    }
}

extension AndroidWindow {
    fileprivate func checkCovered(peer: Int32) {
        precondition(fcntl(peer, F_SETFL, O_NONBLOCK) == 0)
        let close = Int64.min | (9 << 32), covered = Int64.min | (10 << 32)
        let w = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 280, height: 160),
                         styleMask: [.titled, .closable], backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        w.title = "Aether · covered fixture"
        w.delegate = self
        window = w
        w.orderFrontRegardless()
        let lid = NSWindow(contentRect: w.frame.insetBy(dx: -60, dy: -60),
                           styleMask: [.borderless], backing: .buffered, defer: false)
        lid.isReleasedWhenClosed = false
        lid.isOpaque = true
        lid.backgroundColor = .darkGray
        lid.level = .floating

        func packets() -> [Int64] {
            var all: [Int64] = [], value: Int64 = 0
            while Darwin.read(peer, &value, 8) == 8 { all.append(Int64(littleEndian: value)) }
            return all
        }
        func offer(_ number: Int64) {
            closing = false
            awaitingVisible = false
            last = 5
            pending = number
            receipt = DisplayReceipt()
        }
        func drop(_ number: Int64) {
            observe(.gpu(true), number, 8)
            observe(.display(0), number, 8)
        }
        func check(_ name: String, _ expected: [Int64], left: Int64?) {
            let sent = packets()
            guard sent == expected, pending == left, !ending else {
                print("FAILED \(name): \(sent) pending=\(String(describing: pending))")
                exit(1)
            }
            print("ok \(name)")
        }
        func wait(visible: Bool, _ tries: Int = 80, then: @escaping @MainActor () -> Void) {
            if w.occlusionState.contains(.visible) == visible { then(); return }
            guard tries > 0 else { print("BLOCKED window never became visible=\(visible)"); exit(3) }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { wait(visible: visible, tries - 1, then: then) }
        }
        wait(visible: true) {
            offer(6)
            _ = self.windowShouldClose(w)
            check("visible close keeps its frame", [close], left: 6)
            lid.orderFrontRegardless()
            wait(visible: false) {
                offer(6)
                drop(6)
                check("covered window without a close request waits", [], left: 6)
                _ = self.windowShouldClose(w)
                check("close after the drop", [close, covered | 6], left: nil)
                self.withdrawCovered()
                check("one withdrawal per offer", [], left: nil)
                offer(7)
                _ = self.windowShouldClose(w)
                check("frame still in Metal", [close], left: 7)
                drop(7)
                check("drop after the close", [covered | 7], left: nil)
                offer((1 << 62) | 3)
                drop((1 << 62) | 3)
                _ = self.windowShouldClose(w)
                check("panel offer", [close, covered], left: nil)
                exit(0)
            }
        }
    }
}
