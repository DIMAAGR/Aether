// Run against the same Aether Crash view without reading any user logs.
import AppKit

@main
struct CrashCheck {
    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        var report = CrashReport(package: "dev.aether.diagnostics")
        report.receive("AETHER_BUILD 0.14.0 (build 104)")
        report.receive("AETHER_LAUNCH_ERROR Unsupported activity declaration")
        precondition(!report.crashed)
        report.receive("unrelated output")
        report.receive("AETHER_STACK java.lang.UnsupportedOperationException em main")
        report.receive("AETHER_STACK   at example.Main.onCreate(Main.java:10)")
        precondition(report.crashed && report.frames.count == 2 && !report.details.contains("unrelated"))
        report.receive("AETHER_FIRST_FRAME")
        precondition(report.presented)
        let timer = Timer(timeInterval: 1.0, repeats: false) { _ in
            MainActor.assumeIsolated {
                guard let panel = NSApp.modalWindow, panel.title == "Aether Crash",
                      panel.isVisible, panel.frame.width >= 500, panel.frame.height >= 300 else { exit(2) }
                print("Native diagnostic panel", panel.frame.size)
                NSApp.stopModal(withCode: .cancel)
            }
        }
        RunLoop.main.add(timer, forMode: .modalPanel)
        precondition(!report.show())
        for _ in 0..<100 { report.receive("AETHER_STACK " + String(repeating: "x", count: 600)) }
        precondition(report.frames.count == 64 && report.frames.last?.count == 512)
        print("Launch failure, stack, presentation and bounded details checked")
    }
}
