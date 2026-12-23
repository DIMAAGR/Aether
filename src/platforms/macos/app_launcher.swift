// The launcher owns its Dock presence. Only the existing CLI chooses which
// installed identities may run and owns the lifetime of Android workers.
import AppKit
import UserNotifications

@main
@MainActor
final class Launcher: NSObject, NSApplicationDelegate {
    private var session = Process()
    private var closing = false
    private let loading = DockLoading()
    private var progress = Pipe()
    // The only writer belongs to this launcher. EOF requests orderly close,
    // including if the launcher disappears during startup.
    private var commands = Pipe()
    private var quitting = false
    private var outputTask: Task<Void, Never>?
    private var report = CrashReport(package: "Aether")
    private let notices = Notices()

    static func main() {
        let app = NSApplication.shared
        let launcher = Launcher()
        app.delegate = launcher
        app.setActivationPolicy(.regular)
        withExtendedLifetime(launcher) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        notices.opened = { [weak self] in self?.reopen() }
        notices.answered = { [weak self] number, action in
            self?.request([2] + withUnsafeBytes(of: number.bigEndian, Array.init) + [action])
        }
        UNUserNotificationCenter.current().delegate = notices
        launch()
    }

    // The user comes back from the settings of macOS through here too.
    func applicationDidBecomeActive(_ notification: Notification) {
        notices.check()
    }

    // The path is a hint. After Aether moves, its bundle identifier finds it.
    private static func cli() -> String? {
        func usable(_ value: Any?) -> String? {
            guard let path = value as? String, path.hasPrefix("/"),
                  FileManager.default.isExecutableFile(atPath: path) else { return nil }
            return path
        }
        if let path = usable(Bundle.main.object(forInfoDictionaryKey: "AetherCLI")) { return path }
        guard let id = Bundle.main.object(forInfoDictionaryKey: "AetherInstaller") as? String,
              let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: id) else { return nil }
        return usable(Bundle(url: app)?.object(forInfoDictionaryKey: "AetherCLI"))
    }

    private func launch() {
        guard let package = Bundle.main.object(forInfoDictionaryKey: "AetherPackage") as? String,
              package.range(of: #"^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)+$"#,
                            options: .regularExpression) != nil else {
            finish("Reinstale o launcher pelo Aether.")
            return
        }
        guard let cli = Self.cli() else {
            report = CrashReport(package: package)
            finish("O Aether não foi encontrado neste Mac. Reinstale o Aether e tente de novo.")
            return
        }
        report = CrashReport(package: package)
        session.executableURL = URL(fileURLWithPath: cli)
        session.arguments = ["open", package, "--regime", "quickcore"]
        var environment = ProcessInfo.processInfo.environment
        environment["AETHER_LAUNCHER_PACKAGE"] = package
        environment["AETHER_LAUNCHER_CONTROL"] = "1"
        session.environment = environment
        session.standardInput = commands
        let fd = commands.fileHandleForWriting.fileDescriptor
        guard fcntl(fd, F_SETNOSIGPIPE, 1) == 0,
              fcntl(fd, F_SETFL, O_NONBLOCK) == 0 else {
            finish("Não foi possível abrir o canal da janela.")
            return
        }
        session.standardOutput = progress
        loading.begin()
        session.terminationHandler = { [weak self] child in
            let success = child.terminationReason == .exit && child.terminationStatus == 0
            let status = child.terminationStatus
            Task { @MainActor [weak self] in
                guard let self else { return }
                await self.outputTask?.value
                await self.notices.end()
                self.finish(success ? nil : self.report.message ?? "\(package) encerrou com código \(status).")
            }
        }
        do {
            try session.run()
            let output = progress.fileHandleForReading
            outputTask = Task { [weak self] in
                do {
                    for try await line in output.bytes.lines {
                        if self?.notices.receive(line) == true { continue }
                        self?.report.receive(line)
                        if line == "AETHER_FIRST_FRAME" {
                            self?.loading.end()
                        }
                    }
                } catch {
                    self?.loading.end()
                }
            }
        } catch {
            finish("Não foi possível iniciar o Aether. Reinstale o launcher a partir da CLI.")
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        reopen()
        return false
    }

    private func reopen() {
        request([1])
    }

    private func request(_ bytes: [UInt8]) {
        guard !quitting, !closing, session.isRunning else { return }
        let fd = commands.fileHandleForWriting.fileDescriptor
        // A full pipe already contains at least one identical request.
        while Darwin.write(fd, bytes, bytes.count) == -1 && errno == EINTR {}
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if closing || !session.isRunning { return .terminateNow }
        if !quitting {
            quitting = true
            try? commands.fileHandleForWriting.close()
        }
        return .terminateLater
    }

    private func finish(_ message: String?) {
        loading.end()
        closing = true
        if let message, !quitting {
            report.message = message
            try? FileHandle.standardError.write(contentsOf: Data("\(message)\n".utf8))
            if report.show() {
                session = Process()
                commands = Pipe()
                progress = Pipe()
                outputTask = nil
                closing = false
                launch()
                return
            }
        }
        if quitting {
            NSApp.reply(toApplicationShouldTerminate: true)
        } else {
            NSApp.terminate(nil)
        }
    }
}
