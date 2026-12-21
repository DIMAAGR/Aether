// Compile instead of main.swift, never with the shipped Installer.
import AppKit

@main struct Check {
    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let owner = Installer()
        owner.showWelcome()
        guard let welcome = owner.welcome, welcome.isVisible else { exit(2) }
        print("Welcome", welcome.frame.size)
        let urls = CommandLine.arguments.dropFirst().map { URL(fileURLWithPath: $0) }
        precondition(urls.count == 2)
        owner.application(app, open: urls)
        precondition(owner.windows.count == 2 && owner.welcome == nil)
        let deadline = Date().addingTimeInterval(30)
        while owner.windows.values.contains(where: { $0.metadata == nil && $0.error == nil }) && Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        }
        RunLoop.main.run(until: Date().addingTimeInterval(0.3))
        for (window, doc) in owner.windows {
            print("Panel", window.frame.size, "fitting", window.contentView!.fittingSize)
            guard doc.metadata != nil, doc.icon != nil, window.frame.height > 475 else {
                print(doc.error ?? "Missing fields or clipped panel")
                exit(3)
            }
            let height = window.frame.height
            doc.expanded = true
            RunLoop.main.run(until: Date().addingTimeInterval(0.25))
            guard window.frame.height > height else { print("Clipped permissions"); exit(4) }
            window.performClose(nil)
            precondition(doc.closed && !doc.installing && doc.result == nil)
        }
        precondition(owner.windows.isEmpty)
        print("Two independent reviews, decoded icons, permission expansion and cancellation passed")
    }
}
