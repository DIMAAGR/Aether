// A local, on-demand diagnostic. No upload, log discovery or resident service.
import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct CrashReport {
    let package: String
    var build = ""
    var message: String?
    var frames: [String] = []
    var presented = false
    var absent = false

    mutating func receive(_ line: String) {
        if line == "AETHER_FIRST_FRAME" { presented = true }
        if line == "AETHER_LAUNCH_ABSENT" { absent = true }
        for prefix in ["AETHER_BUILD ", "AETHER_LAUNCH_ERROR ", "AETHER_STACK "] where line.hasPrefix(prefix) {
            let value = String(line.dropFirst(prefix.count).prefix(512))
            switch prefix {
            case "AETHER_BUILD ": build = value
            case "AETHER_LAUNCH_ERROR ": message = value
            default: if frames.count < 64 { frames.append(value) }
            }
        }
    }

    var crashed: Bool { presented || !frames.isEmpty }
    var title: String { crashed ? "O aplicativo encerrou inesperadamente" : "Não foi possível abrir o aplicativo" }
    var details: String {
        ([package, build, "QuickCore", message ?? ""] + frames).filter { !$0.isEmpty }.joined(separator: "\n")
    }

    @MainActor func show() -> Bool {
        let panel = CrashPanel(contentRect: .zero, styleMask: [.titled, .closable], backing: .buffered, defer: false)
        panel.title = "Aether Crash"
        panel.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: CrashView(report: self))
        panel.contentView = host
        panel.setContentSize(host.fittingSize)
        panel.center()
        NSApp.activate(ignoringOtherApps: true)
        let response = NSApp.runModal(for: panel)
        panel.orderOut(nil)
        return response == .OK
    }
}

/// Hands an APK the user picks to the installer, which reviews it and asks.
@MainActor private enum Reinstall {
    static func choose() -> Bool {
        let id = Bundle.main.object(forInfoDictionaryKey: "AetherInstaller") as? String ?? ""
        guard let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: id) else {
            let alert = NSAlert()
            alert.messageText = "O Aether Installer não foi encontrado"
            alert.informativeText = "Para reinstalar pelo Terminal, use aether install <caminho.apk>."
            alert.runModal()
            return false
        }
        let picker = NSOpenPanel()
        picker.message = "Escolha o APK do aplicativo"
        picker.allowedContentTypes = [UTType(filenameExtension: "apk") ?? .data]
        guard picker.runModal() == .OK, let file = picker.url else { return false }
        NSWorkspace.shared.open([file], withApplicationAt: app, configuration: NSWorkspace.OpenConfiguration())
        return true
    }
}

private final class CrashPanel: NSPanel {
    override func performClose(_ sender: Any?) {
        NSApp.stopModal(withCode: .cancel)
    }
}

private final class DiagnosticsState: ObservableObject {
    @Published var expanded = true
    @Published var copied = false
}

private struct CrashPulse: Shape {
    func path(in rect: CGRect) -> Path {
        var result = Path()
        let points: [(CGFloat, CGFloat)] = [
            (0.16, 0.52), (0.32, 0.52), (0.42, 0.25),
            (0.58, 0.75), (0.69, 0.52), (0.84, 0.52)
        ]
        for (index, point) in points.enumerated() {
            let p = CGPoint(x: rect.minX + rect.width * point.0, y: rect.minY + rect.height * point.1)
            if index == 0 { result.move(to: p) } else { result.addLine(to: p) }
        }
        return result
    }
}

/// The icon of the app, which the launcher carries, with the mark of a crash.
private struct CrashIcon: View {
    var body: some View {
        Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 56, height: 56)
            .overlay(alignment: .bottomTrailing) { CrashBadge().offset(x: 5, y: 5) }
    }
}

private struct CrashBadge: View {
    private var pulse: some View {
        CrashPulse()
            .stroke(Color(red: 1, green: 0.30, blue: 0.17),
                    style: StrokeStyle(lineWidth: 2.2, lineCap: .round, lineJoin: .round))
            .frame(width: 24, height: 24)
    }

    var body: some View {
        let tile = RoundedRectangle(cornerRadius: 7, style: .continuous)
        #if compiler(>=6.2)
        if #available(macOS 26.0, *) {
            pulse.glassEffect(.regular, in: tile)
        } else {
            pulse.background(.regularMaterial, in: tile)
        }
        #else
        pulse.background(.regularMaterial, in: tile)
        #endif
    }
}

private struct CrashView: View {
    let report: CrashReport
    @ObservedObject private var state = DiagnosticsState()
    private let date = Date()

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 14) {
                CrashIcon().accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 6) {
                    Text(report.title).font(.headline)
                    Text(report.package).textSelection(.enabled)
                    Text(report.message ?? "").foregroundStyle(.secondary)
                        .lineLimit(3).fixedSize(horizontal: false, vertical: true)
                    Text("QuickCore · \(date.formatted(date: .abbreviated, time: .shortened)) · \(report.build)")
                        .font(.caption).foregroundStyle(.secondary)
                }
            }.padding(20)
            VStack(spacing: 0) {
                HStack {
                    Button { state.expanded.toggle() } label: {
                        Label("Detalhes da falha", systemImage: state.expanded ? "chevron.down" : "chevron.right")
                    }.buttonStyle(.plain)
                    Spacer()
                    Button {
                        NSPasteboard.general.clearContents()
                        state.copied = NSPasteboard.general.setString(report.details, forType: .string)
                    } label: {
                        Label(state.copied ? "Copiado" : "Copiar", systemImage: "doc.on.doc")
                    }.controlSize(.small)
                }.padding(10)
                if state.expanded {
                    Divider()
                    ScrollView([.horizontal, .vertical]) {
                        Text(verbatim: report.details).font(.system(size: 11, design: .monospaced))
                            .textSelection(.enabled).fixedSize().padding(10)
                    }.frame(height: 175).background(Color(nsColor: .textBackgroundColor))
                }
            }
            .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color.secondary.opacity(0.25)))
            .clipShape(RoundedRectangle(cornerRadius: 8)).padding(.horizontal, 20).padding(.bottom, 18)
            Divider()
            HStack {
                Button {
                    if let url = URL(string: "https://github.com/DIMAAGR/Aether/issues/new") {
                        NSWorkspace.shared.open(url)
                    }
                } label: { Label("Relatar problema", systemImage: "flag") }
                .buttonStyle(.plain).help("Abre o GitHub sem enviar dados do aplicativo.")
                Spacer()
                if report.absent {
                    Button("Reinstalar…") {
                        if Reinstall.choose() { NSApp.stopModal(withCode: .cancel) }
                    }
                } else {
                    Button("Reabrir") { NSApp.stopModal(withCode: .OK) }
                }
                Button("Fechar") { NSApp.stopModal(withCode: .cancel) }.keyboardShortcut(.defaultAction)
            }.padding(16)
        }.frame(width: 550)
    }
}
