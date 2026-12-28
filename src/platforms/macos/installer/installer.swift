import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct Metadata: Decodable {
    let package, label, digest, version, code, minimum, target, abi, scheme, signer: String
    let size: Int64
    let permissions: [String]
    let existingVersion: String?
    let existingCode: String?
    let sameSigner: Bool?
    let downgrade: Bool?
    let existingInstaller: String?

    enum CodingKeys: String, CodingKey {
        case package, label, digest, version, code, minimum, target, abi, scheme, signer, size, permissions
        case existingVersion = "existing_version"
        case existingCode = "existing_code"
        case sameSigner = "same_signer"
        case downgrade
        case existingInstaller = "existing_installer"
    }

    var isUpdate: Bool { existingVersion != nil || existingCode != nil }
    var updateBlocked: String? {
        guard isUpdate else { return nil }
        if sameSigner == false {
            return "A assinatura não coincide com o aplicativo já instalado. Remova-o antes para trocar de assinatura."
        }
        if downgrade == true {
            return "Esta versão é anterior à já instalada. O downgrade não é permitido."
        }
        return nil
    }
}

struct InstallSourceMeta: Decodable {
    let installer: String
    let packageSource: Int?

    enum CodingKeys: String, CodingKey {
        case installer
        case packageSource = "package_source"
    }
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
    @Published var sourceMeta: InstallSourceMeta?
    @Published var expanded = false
    @Published var error: String?
    @Published var result: String?
    @Published var installing = false
    @Published var wasUpdate = false
    var icon: NSImage?
    var closed = false

    init(_ file: URL) { self.file = file }

    /// The folder of the file, or the folder itself when an app comes in
    /// several APKs.
    private static func folder(of item: URL) -> URL {
        item.pathExtension.lowercased() == "apk" ? item.deletingLastPathComponent() : item
    }

    private static func readSourceMeta(nextTo item: URL) -> InstallSourceMeta? {
        let sidecar = folder(of: item).appendingPathComponent(".aether-source.json")
        guard let values = try? sidecar.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey]),
              values.isRegularFile == true,
              values.isSymbolicLink != true,
              let size = values.fileSize, size > 0, size <= 1024,
              let data = try? Data(contentsOf: sidecar),
              let parsed = try? JSONDecoder().decode(InstallSourceMeta.self, from: data),
              !parsed.installer.isEmpty else {
            return nil
        }
        return parsed
    }

    /// The files of an app that asked for the installation leave with this
    /// window, and the session that waits hears how it ended.
    func releaseStaged() {
        let folder = Self.folder(of: file)
        guard folder.lastPathComponent.hasPrefix("aether-pi-"), Self.readSourceMeta(nextTo: file) != nil else { return }
        try? FileManager.default.removeItem(at: folder)
    }

    func inspect() {
        let directory = (try? file.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true
        guard file.isFileURL, directory || file.pathExtension.lowercased() == "apk" else {
            error = "Escolha um arquivo .apk local ou a pasta com os APKs de um app."
            return
        }
        let path = file.path
        let url = file
        InstallerCLI.queue.async { [weak self] in
            do {
                let (data, _) = try InstallerCLI.run(["--preview", path])
                guard let end = data.firstIndex(of: 10) else { throw CocoaError(.fileReadCorruptFile) }
                let metadata = try JSONDecoder().decode(Metadata.self, from: data[..<end])
                let icon = data.suffix(from: end + 1)
                let source = Self.readSourceMeta(nextTo: url)
                DispatchQueue.main.async { [weak self] in
                    guard let self, !closed else { return }
                    self.icon = icon.isEmpty ? nil : NSImage(data: icon)
                    self.sourceMeta = source
                    self.metadata = metadata
                }
            } catch {
                DispatchQueue.main.async { [weak self] in self?.error = error.localizedDescription }
            }
        }
    }

    func install() {
        guard let metadata, metadata.updateBlocked == nil, !closed, !installing, error == nil, result == nil else { return }
        installing = true
        wasUpdate = metadata.isUpdate
        var args = ["--confirmed", metadata.digest]
        if metadata.isUpdate {
            args.append("--update")
        }
        if let src = sourceMeta {
            args.append(contentsOf: ["--installer", src.installer])
            if let code = src.packageSource, (0...5).contains(code) {
                args.append(contentsOf: ["--package-source", String(code)])
            }
        }
        args.append(file.path)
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

/// One opening of a container. The app shows its own window and Dock icon, so
/// this process only waits, without a Dock icon, to explain a failure.
@MainActor final class Opening {
    private let child = Process()

    func start(_ file: URL, ended: @escaping @MainActor (String?) -> Void) {
        guard let cli = Bundle.main.object(forInfoDictionaryKey: "AetherCLI") as? String,
              cli.hasPrefix("/") else { return ended("O Aether não foi encontrado neste Mac.") }
        child.executableURL = URL(fileURLWithPath: cli)
        child.arguments = ["open", file.path, "--regime", "quickcore"]
        child.standardInput = FileHandle.nullDevice
        child.standardOutput = FileHandle.nullDevice
        let errors = Pipe()
        child.standardError = errors
        do { try child.run() } catch { return ended(error.localizedDescription) }
        let child = child
        DispatchQueue.global(qos: .userInitiated).async {
            // Only the end matters: a session may write for hours.
            var tail = Data()
            while case let data = errors.fileHandleForReading.availableData, !data.isEmpty {
                tail = Data((tail + data).suffix(4096))
            }
            child.waitUntilExit()
            let lines = String(decoding: tail, as: UTF8.self).split(separator: "\n")
            let reason = lines.last { $0.hasPrefix("open: ") }.map { String($0.dropFirst(6)) }
            let failed = child.terminationReason != .exit || child.terminationStatus != 0
            DispatchQueue.main.async {
                ended(failed ? reason ?? "O aplicativo encerrou inesperadamente." : nil)
            }
        }
    }
}

@MainActor final class Installer: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var windows: [NSWindow: Document] = [:]
    var welcome: NSWindow?
    var openings: [ObjectIdentifier: Opening] = [:]
    func applicationDidFinishLaunching(_ notification: Notification) {
        if windows.isEmpty && openings.isEmpty { showWelcome() }
    }
    func application(_ sender: NSApplication, open urls: [URL]) { open(urls) }
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if windows.isEmpty { showWelcome() }
        return true
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { openings.isEmpty }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        windows.values.contains { $0.installing } ? .terminateCancel : .terminateNow
    }
    func windowShouldClose(_ sender: NSWindow) -> Bool { windows[sender]?.installing != true }
    func windowWillClose(_ notification: Notification) {
        guard let window = notification.object as? NSWindow else { return }
        if let document = windows.removeValue(forKey: window) {
            document.closed = true
            document.releaseStaged()
        }
        if window == welcome { welcome = nil }
    }
    private func window<V: View>(_ view: V) -> NSWindow {
        NSApp.setActivationPolicy(.regular)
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
    private func start(_ container: URL) {
        if windows.isEmpty && welcome == nil { NSApp.setActivationPolicy(.accessory) }
        let opening = Opening()
        let id = ObjectIdentifier(opening)
        openings[id] = opening
        opening.start(container) { [weak self] reason in
            guard let self else { return }
            if let reason {
                try? FileHandle.standardError.write(contentsOf: Data("\(reason)\n".utf8))
                NSApp.activate(ignoringOtherApps: true)
                let alert = NSAlert()
                alert.messageText = "Não foi possível abrir \(container.lastPathComponent)"
                alert.informativeText = reason
                alert.runModal()
            }
            openings.removeValue(forKey: id)
            if openings.isEmpty && windows.isEmpty && welcome == nil { NSApp.terminate(nil) }
        }
    }
    func open(_ urls: [URL]) {
        for url in urls {
            if url.isFileURL && url.pathExtension.lowercased() == "aet" {
                start(url)
                continue
            }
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
        picker.canChooseDirectories = true
        if picker.runModal() == .OK { open(picker.urls) }
    }
}
