// The launcher owns its Dock presence. Only the existing CLI chooses which
// installed identities may run and owns the lifetime of Android workers.
import AppKit

@main
@MainActor
final class Launcher: NSObject, NSApplicationDelegate {
    private let session = Process()
    private var closing = false
    private let loading = DockLoading()
    private let progress = Pipe()

    static func main() {
        let app = NSApplication.shared
        let launcher = Launcher()
        app.delegate = launcher
        app.setActivationPolicy(.regular)
        withExtendedLifetime(launcher) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        guard let cli = Bundle.main.object(forInfoDictionaryKey: "AetherCLI") as? String,
              cli.hasPrefix("/"),
              let package = Bundle.main.object(forInfoDictionaryKey: "AetherPackage") as? String,
              package.range(of: #"^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)+$"#,
                            options: .regularExpression) != nil else {
            finish("Reinstale o launcher pelo Aether.")
            return
        }
        session.executableURL = URL(fileURLWithPath: cli)
        session.arguments = ["run", package, "--regime", "quickcore"]
        var environment = ProcessInfo.processInfo.environment
        environment["AETHER_LAUNCHER_PACKAGE"] = package
        session.environment = environment
        session.standardInput = FileHandle.nullDevice
        session.standardOutput = progress
        loading.begin()
        session.terminationHandler = { [weak self] child in
            let success = child.terminationReason == .exit && child.terminationStatus == 0
            DispatchQueue.main.async {
                self?.finish(success ? nil :
                    "A execução pode estar pendente de admissão. Confira a instalação de \(package) e o diagnóstico na CLI do Aether.")
            }
        }
        do {
            try session.run()
            let output = progress.fileHandleForReading
            Task { [weak self] in
                do {
                    for try await line in output.bytes.lines where line == "AETHER_FIRST_FRAME" {
                        self?.loading.end()
                    }
                } catch {
                    self?.loading.end()
                }
            }
        } catch {
            finish("Não foi possível iniciar o Aether. Reinstale o launcher a partir da CLI.")
        }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        // Never abandon a running supervisor or signal workers directly.
        if closing || !session.isRunning { return .terminateNow }
        let alert = NSAlert()
        alert.messageText = "Feche a janela do aplicativo para encerrar a sessão."
        alert.runModal()
        return .terminateCancel
    }

    private func finish(_ message: String?) {
        loading.end()
        closing = true
        if let message {
            let alert = NSAlert()
            alert.messageText = "O Aether não conseguiu abrir o aplicativo."
            alert.informativeText = message
            NSApp.activate(ignoringOtherApps: true)
            alert.runModal()
        }
        NSApp.terminate(nil)
    }
}
