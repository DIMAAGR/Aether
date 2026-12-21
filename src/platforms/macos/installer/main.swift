import AppKit

@main struct InstallerMain {
    @MainActor static func main() {
        let app = NSApplication.shared
        let installer = Installer()
        app.setActivationPolicy(.regular)
        app.delegate = installer
        let bar = NSMenu()
        let main = NSMenu()
        bar.addItem(withTitle: "", action: nil, keyEquivalent: "").submenu = main
        main.addItem(withTitle: "Encerrar Aether Installer", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let files = NSMenu(title: "Arquivo")
        bar.addItem(withTitle: "", action: nil, keyEquivalent: "").submenu = files
        files.addItem(withTitle: "Abrir APK…", action: #selector(Installer.choose), keyEquivalent: "o").target = installer
        files.addItem(withTitle: "Fechar", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        app.mainMenu = bar
        app.run()
    }
}
