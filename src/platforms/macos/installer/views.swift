import SwiftUI
import UniformTypeIdentifiers

private let indigo = Color(red: 0.26, green: 0.23, blue: 0.79)
private let line = Color(nsColor: .separatorColor)

private final class DragState: ObservableObject {
    @Published var active = false
}

struct DropView: View {
    let owner: Installer
    @ObservedObject private var drag = DragState()
    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: "shippingbox").font(.system(size: 42, weight: .light)).foregroundStyle(indigo)
            Text("Solte seu APK aqui").font(.title2.weight(.semibold))
            Text("Ou escolha um arquivo para conferir os detalhes antes de instalar.")
                .foregroundStyle(.secondary).multilineTextAlignment(.center)
                .frame(width: 320)
            Button("Escolher APK…") { owner.choose() }
                .buttonStyle(.borderedProminent).tint(indigo).controlSize(.large).padding(.top, 6)
        }
        .frame(width: 512, height: 272)
        .background(indigo.opacity(drag.active ? 0.12 : 0.025))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(drag.active ? indigo : .secondary.opacity(0.55),
                                                         style: StrokeStyle(lineWidth: 1.5, dash: [6, 5])))
        .contentShape(Rectangle())
        .onDrop(of: [UTType.fileURL], isTargeted: $drag.active) { providers in
            for provider in providers {
                provider.loadDataRepresentation(forTypeIdentifier: UTType.fileURL.identifier) { data, _ in
                    guard let data, let url = URL(dataRepresentation: data, relativeTo: nil) else { return }
                    DispatchQueue.main.async { owner.open([url]) }
                }
            }
            return !providers.isEmpty
        }
        .padding(24)
        .background(Color(nsColor: .controlBackgroundColor))
    }
}

private struct Primary: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.foregroundStyle(.white).fontWeight(.medium)
            .padding(.horizontal, 19).frame(height: 32)
            .background(indigo.opacity(configuration.isPressed ? 0.75 : 1), in: RoundedRectangle(cornerRadius: 7))
    }
}

// Highlight common sensitive requests, not effective permissions or an authorization decision.
private func sensitive(_ name: String) -> Bool {
    let prefix = "android.permission."
    guard name.hasPrefix(prefix) else { return false }
    return ["CAMERA", "RECORD_AUDIO", "ACCESS_FINE_LOCATION", "ACCESS_COARSE_LOCATION",
            "ACCESS_BACKGROUND_LOCATION", "READ_CONTACTS", "WRITE_CONTACTS", "READ_CALENDAR",
            "WRITE_CALENDAR", "READ_SMS", "SEND_SMS", "RECEIVE_SMS", "READ_CALL_LOG",
            "READ_PHONE_STATE", "CALL_PHONE", "READ_MEDIA_IMAGES", "READ_MEDIA_VIDEO",
            "READ_MEDIA_AUDIO", "READ_EXTERNAL_STORAGE", "WRITE_EXTERNAL_STORAGE",
            "MANAGE_EXTERNAL_STORAGE", "BODY_SENSORS", "BLUETOOTH_SCAN", "BLUETOOTH_CONNECT",
            "SYSTEM_ALERT_WINDOW", "REQUEST_INSTALL_PACKAGES"].contains(String(name.dropFirst(prefix.count)))
}

struct ReviewView: View {
    @ObservedObject var document: Document
    private func row(_ key: String, _ value: String, mono: Bool = false, reveal: Bool = false) -> some View {
        HStack(spacing: 8) {
            Text(key).foregroundStyle(.secondary).frame(width: 132, alignment: .leading)
            Text(verbatim: value).font(mono ? .system(size: 12, design: .monospaced) : .body)
                .lineLimit(1).truncationMode(.middle).textSelection(.enabled).help(value)
            Spacer(minLength: 0)
            if reveal {
                Button("Ver no Finder") { NSWorkspace.shared.activateFileViewerSelecting([document.file]) }
                    .buttonStyle(.plain).foregroundStyle(.tint).fixedSize()
            }
        }.padding(.horizontal, 12).frame(height: 35)
    }

    private func permissions(_ names: [String]) -> some View {
        let count = names.filter(sensitive).count
        return VStack(spacing: 0) {
            Button { document.expanded.toggle() } label: {
                HStack {
                    Image(systemName: document.expanded ? "chevron.down" : "chevron.right")
                        .font(.caption).foregroundStyle(.secondary)
                    Text("Permissões").fontWeight(.medium)
                    Spacer()
                    Text("\(names.count) solicitadas").foregroundStyle(.secondary)
                    if count > 0 { Text("·  \(count) em destaque").foregroundStyle(.orange) }
                }.padding(.horizontal, 12).frame(height: 38).contentShape(Rectangle())
            }.buttonStyle(.plain).disabled(names.isEmpty)
            if document.expanded {
                Divider()
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 6) {
                        ForEach(names.indices, id: \.self) { i in
                            Text(verbatim: names[i]).font(.system(size: 11, design: .monospaced))
                                .foregroundStyle(sensitive(names[i]) ? Color.orange : .primary)
                                .textSelection(.enabled)
                        }
                    }.frame(maxWidth: .infinity, alignment: .leading).padding(10)
                }.frame(height: min(130, CGFloat(names.count * 22 + 16)))
            }
        }.overlay(RoundedRectangle(cornerRadius: 8).stroke(line))
    }

    private func details(_ m: Metadata) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 16) {
                Image(nsImage: document.icon ?? NSWorkspace.shared.icon(forFile: document.file.path))
                    .resizable().scaledToFit().frame(width: 64, height: 64)
                    .clipShape(RoundedRectangle(cornerRadius: 15))
                VStack(alignment: .leading, spacing: 5) {
                    Text(verbatim: m.label).font(.system(size: 18, weight: .semibold)).lineLimit(1)
                    Text(verbatim: m.signer.isEmpty ? m.package : "Certificado SHA-256 · " + m.signer)
                        .foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                        .textSelection(.enabled).help(m.signer)
                    Label("Assinatura verificada · \(m.scheme)", systemImage: "checkmark.circle.fill")
                        .foregroundStyle(.green).font(.callout)
                }
                Spacer()
            }.padding(.bottom, 8)
            VStack(spacing: 0) {
                if m.isUpdate {
                    row("Instalado", (m.existingVersion ?? "—") + ((m.existingCode ?? "").isEmpty ? "" : " (\(m.existingCode!))"))
                    Divider()
                }
                row(m.isUpdate ? "Nova versão" : "Versão", m.version + (m.code.isEmpty ? "" : " (\(m.code))"))
                Divider()
                row("Pacote", m.package, mono: true)
                if let src = document.sourceMeta {
                    Divider()
                    row("Origem", src.installer, mono: true)
                }
                Divider()
                row("Tamanho", ByteCountFormatter.string(fromByteCount: m.size, countStyle: .file))
                Divider()
                row("Arquitetura", m.abi.isEmpty ? "Sem bibliotecas nativas declaradas" : m.abi)
                Divider()
                row("Android", "Mínimo API \(m.minimum) · Alvo API \(m.target)")
                Divider()
                row("Arquivo", document.file.lastPathComponent, mono: true, reveal: true)
            }.overlay(RoundedRectangle(cornerRadius: 8).stroke(line))
            permissions(m.permissions)
            if let blocked = m.updateBlocked {
                Label(blocked, systemImage: "exclamationmark.triangle.fill")
                    .font(.callout).foregroundStyle(.orange).fixedSize(horizontal: false, vertical: true)
            } else if m.isUpdate {
                Label("Os dados e permissões do aplicativo instalado serão preservados.", systemImage: "arrow.triangle.2.circlepath.circle.fill")
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            } else {
                Label(m.scheme == "v1" ? "Assinatura v1. O Aether pode armazenar este APK, mas não executá-lo." :
                      "Instale apenas APKs de fontes confiáveis. A assinatura não garante a origem nem a compatibilidade com o Aether.",
                      systemImage: "info.circle.fill")
                    .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            Group {
                if let error = document.error {
                    VStack(spacing: 12) {
                        Image(systemName: "exclamationmark.triangle").font(.largeTitle).foregroundStyle(.orange)
                        Text(document.installing || document.metadata != nil ? "Instalação interrompida" : "Não foi possível analisar o APK").font(.headline)
                        Text(verbatim: document.file.lastPathComponent).lineLimit(1).truncationMode(.middle)
                        ScrollView { Text(verbatim: error).textSelection(.enabled) }.frame(height: 90)
                    }
                } else if let result = document.result {
                    VStack(spacing: 12) {
                        Image(systemName: "checkmark.circle").font(.largeTitle).foregroundStyle(.green)
                        Text(document.wasUpdate ? "Aplicativo atualizado" : "Aplicativo instalado").font(.title2)
                        Text(verbatim: result).textSelection(.enabled).lineLimit(6).multilineTextAlignment(.center)
                    }.padding(.vertical, 22)
                } else if let m = document.metadata {
                    details(m)
                } else {
                    ProgressView("Conferindo o APK e a assinatura…").padding(.vertical, 48)
                }
            }.frame(maxWidth: .infinity).padding(24)
            Divider()
            HStack {
                Spacer()
                if document.error != nil || document.result != nil {
                    Button("Fechar") { close() }.buttonStyle(Primary())
                } else if document.installing {
                    ProgressView().controlSize(.small)
                    Text(document.wasUpdate ? "Atualizando…" : "Instalando…")
                } else {
                    Button("Cancelar") { close() }.keyboardShortcut(.cancelAction).controlSize(.large)
                    if let m = document.metadata, m.updateBlocked == nil {
                        Button(m.isUpdate ? "Atualizar" : "Instalar") { document.install() }.buttonStyle(Primary())
                    }
                }
            }.padding(.horizontal, 24).frame(height: 58).background(Color(nsColor: .windowBackgroundColor))
        }.frame(width: 560).background(Color(nsColor: .controlBackgroundColor)).tint(indigo)
    }
    private func close() {
        NSApp.windows.first { ($0.delegate as? Installer)?.windows[$0] === document }?.performClose(nil)
    }
}
