import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct Metadata: Decodable {
    let package, label, digest, version, code, minimum, target, abi, scheme, signer: String
    let size: Int64
    let permissions: [String]
}

// One verifier at a time, including multi-selection in Finder. A child receives
// only an absolute local path and, on explicit confirmation, its reviewed digest.
enum InstallerCLI {
    static let queue = DispatchQueue(label: "dev.aether.installer.cli", qos: .userInitiated)
    static func run(_ args: [String]) throws -> (Data, String) {
        guard let cli = Bundle.main.object(forInfoDictionaryKey: "AetherCLI") as? String,
              cli.hasPrefix("/") else { throw CocoaError(.fileNoSuchFile) }
        let child = Process()
        child.executableURL = URL(fileURLWithPath: cli)
        child.arguments = ["install"] + args
        child.standardInput = FileHandle.nullDevice
        let output = Pipe(), errors = Pipe()
        child.standardOutput = output
        child.standardError = errors
        try child.run()
        // Drain both pipes concurrently, including when the verifier fails.
        let reader = DispatchQueue(label: "dev.aether.installer.stderr")
        final class Diagnostic { var data = Data() }
        let diagnostic = Diagnostic()
        reader.async { diagnostic.data = errors.fileHandleForReading.readDataToEndOfFile() }
        let data = output.fileHandleForReading.readDataToEndOfFile()
        child.waitUntilExit()
        reader.sync {}
        let message = String(decoding: diagnostic.data.prefix(4096), as: UTF8.self)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        guard child.terminationReason == .exit && child.terminationStatus == 0 else {
            throw NSError(domain: "Aether", code: Int(child.terminationStatus), userInfo: [
                NSLocalizedDescriptionKey: message.isEmpty ? "A operação foi interrompida." : message])
        }
        return (data, message)
    }
}

@MainActor final class Document: ObservableObject, Identifiable {
    let id = UUID()
    let file: URL
    @Published var metadata: Metadata?
    @Published var expanded = false
    @Published var error: String?
    @Published var result: String?
    @Published var installing = false
    var icon: NSImage?
    var closed = false

    init(_ file: URL) { self.file = file }

    func inspect() {
        guard file.isFileURL, file.pathExtension.lowercased() == "apk" else {
            error = "Escolha um arquivo .apk local."
            return
        }
        let path = file.path
        InstallerCLI.queue.async { [weak self] in
            do {
                let (data, _) = try InstallerCLI.run(["--preview", path])
                guard let end = data.firstIndex(of: 10) else { throw CocoaError(.fileReadCorruptFile) }
                let metadata = try JSONDecoder().decode(Metadata.self, from: data[..<end])
                let icon = data.suffix(from: end + 1)
                DispatchQueue.main.async { [weak self] in
                    guard let self, !closed else { return }
                    self.icon = icon.isEmpty ? nil : NSImage(data: icon)
                    self.metadata = metadata
                }
            } catch {
                DispatchQueue.main.async { [weak self] in self?.error = error.localizedDescription }
            }
        }
    }

    func install() {
        guard let metadata, !closed, !installing, error == nil, result == nil else { return }
        installing = true
        let args = ["--confirmed", metadata.digest, file.path]
        InstallerCLI.queue.async { [weak self] in
            do {
                let (data, warning) = try InstallerCLI.run(args)
                let status = String(decoding: data, as: UTF8.self).split(separator: "\n").last.map(String.init) ?? ""
                DispatchQueue.main.async { [weak self] in
                    self?.result = warning.isEmpty ? status : warning
                    self?.installing = false
                }
            } catch {
                DispatchQueue.main.async { [weak self] in
                    self?.error = error.localizedDescription
                    self?.installing = false
                }
            }
        }
    }
}

@MainActor final class Installer: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var windows: [NSWindow: Document] = [:]
    var welcome: NSWindow?
    func applicationDidFinishLaunching(_ notification: Notification) {
        if windows.isEmpty { showWelcome() }
    }
    func application(_ sender: NSApplication, open urls: [URL]) { open(urls) }
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if windows.isEmpty { showWelcome() }
        return true
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        windows.values.contains { $0.installing } ? .terminateCancel : .terminateNow
    }
    func windowShouldClose(_ sender: NSWindow) -> Bool { windows[sender]?.installing != true }
    func windowWillClose(_ notification: Notification) {
        guard let window = notification.object as? NSWindow else { return }
        windows.removeValue(forKey: window)?.closed = true
        if window == welcome { welcome = nil }
    }
    private func window<V: View>(_ view: V) -> NSWindow {
        let host = NSHostingView(rootView: view)
        let window = NSWindow(contentRect: .zero, styleMask: [.titled, .closable, .miniaturizable],
                              backing: .buffered, defer: false)
        window.title = "Aether Installer"
        window.delegate = self
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.setContentSize(host.fittingSize)
        window.center()
        let offset = CGFloat(windows.count % 6) * 22
        window.setFrameOrigin(NSPoint(x: window.frame.minX + offset, y: window.frame.minY - offset))
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        return window
    }
    func showWelcome() {
        if let welcome { welcome.makeKeyAndOrderFront(nil); return }
        welcome = window(DropView(owner: self))
    }
    func open(_ urls: [URL]) {
        for url in urls {
            if let existing = windows.first(where: { $0.value.file == url }) {
                existing.key.makeKeyAndOrderFront(nil)
                continue
            }
            let doc = Document(url)
            let panel = window(ReviewView(document: doc))
            windows[panel] = doc
            doc.inspect()
        }
        if !windows.isEmpty { welcome?.close() }
    }
    @objc func choose() {
        let picker = NSOpenPanel()
        picker.allowedContentTypes = [UTType(filenameExtension: "apk") ?? .data]
        picker.allowsMultipleSelection = true
        picker.canChooseDirectories = false
        if picker.runModal() == .OK { open(picker.urls) }
    }
}
