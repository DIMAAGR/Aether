import AppKit
import Foundation
import os

// Observe the viewer in Instruments without appending to the capture it reads.
private let viewer = OSSignposter(subsystem: "dev.aether.traces", category: "Viewer")

private func measured<T>(_ name: StaticString, _ body: () throws -> T) rethrows -> T {
    guard viewer.isEnabled else { return try body() }
    let state = viewer.beginInterval(name, id: viewer.makeSignpostID())
    defer { viewer.endInterval(name, state) }
    return try body()
}

struct Span: Decodable {
    let name: String
    let pid, duration, bytes: UInt64
    let span, parent, thread, trace, offset, own, cpu, wait, critical: UInt64?
    let allocations, calls, errors, max, line: UInt64?
    let outcome, module, file: String?

    var failed: Bool {
        (errors ?? 0) > 0 || ["error", "failed", "failure", "panic", "panicked"].contains(outcome?.lowercased() ?? "")
    }

    var category: String {
        String(name.prefix { $0 != "." && $0 != ":" })
    }

    func matches(_ query: String) -> Bool {
        if query.isEmpty || name.localizedCaseInsensitiveContains(query) { return true }
        if module?.localizedCaseInsensitiveContains(query) == true { return true }
        if file?.localizedCaseInsensitiveContains(query) == true { return true }
        if outcome?.localizedCaseInsensitiveContains(query) == true { return true }
        if String(pid).localizedCaseInsensitiveContains(query) { return true }
        guard let thread else { return false }
        return String(thread).localizedCaseInsensitiveContains(query)
    }
}

struct Capture: Decodable {
    let kind: String
    let rows: [Span]
    let partial: Bool
    let filtered: Bool?
    let duration, discarded, loss, generation: UInt64?
    let mode, process, session: String?

    var aggregate: Bool { kind == "methods" }
    var title: String {
        switch kind {
        case "stages": return "Etapas de execução"
        case "events": return "Eventos detalhados"
        default: return "Métodos agregados"
        }
    }

    static func load(_ url: URL) throws -> Capture {
        guard let helper = Bundle.main.url(forAuxiliaryExecutable: "aether-traces-reader") else {
            throw ReadFailure.missing
        }
        let process = Process()
        let pipe = Pipe()
        process.executableURL = helper
        process.arguments = [url.path]
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        try process.run()
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        switch process.terminationStatus {
        case 0: return try JSONDecoder().decode(Capture.self, from: data)
        case 4: throw ReadFailure.size
        case 5: throw ReadFailure.changed
        case 6: throw ReadFailure.format
        default: throw ReadFailure.unreadable
        }
    }
}

enum ReadFailure: Error {
    case missing, size, format, changed, unreadable
    var text: String {
        switch self {
        case .missing: return "O leitor está ausente no aplicativo."
        case .size: return "A captura excede o limite de 64 MiB ou 65.536 registros."
        case .format: return "Use um arquivo stages.jsonl ou uma exportação de telemetria v2 com registros."
        case .changed: return "A captura mudou durante a leitura. Atualize quando a gravação terminar."
        case .unreadable: return "Verifique se o arquivo existe, é legível e não é um link simbólico."
        }
    }
}

struct Source: Identifiable, Hashable {
    let url: URL
    let date: Date
    var id: URL { url }
    var name: String {
        url.lastPathComponent == "stages.jsonl" ? url.deletingLastPathComponent().lastPathComponent : url.lastPathComponent
    }
    var display: String {
        guard name.hasPrefix("activity-") else { return name }
        return "Sessão " + name.dropFirst(9).prefix(8)
    }

    static func discover(_ folder: URL) -> [Source] {
        let manager = FileManager.default
        let keys: Set<URLResourceKey> = [.isSymbolicLinkKey, .isRegularFileKey, .contentModificationDateKey, .isDirectoryKey]
        guard let entries = manager.enumerator(at: folder, includingPropertiesForKeys: Array(keys),
                                              options: [.skipsHiddenFiles, .skipsPackageDescendants]) else { return [] }
        var found: [Source] = []
        var scanned = 0
        while let file = entries.nextObject() as? URL {
            scanned += 1
            if scanned > 12_000 { break }
            guard let info = try? file.resourceValues(forKeys: keys), info.isSymbolicLink != true else {
                entries.skipDescendants()
                continue
            }
            if info.isDirectory == true {
                if entries.level >= 3 || ["session", "app-session", "volume", "data"].contains(file.lastPathComponent) {
                    entries.skipDescendants()
                }
            } else if info.isRegularFile == true,
                      ["stages.jsonl", "trace.json", "telemetry.json", "profile.json"].contains(file.lastPathComponent)
                        || file.pathExtension == "aetrace" {
                found.append(Source(url: file, date: info.contentModificationDate ?? .distantPast))
            }
        }
        return Array(found.sorted { $0.date > $1.date }.prefix(200))
    }
}

func elapsed(_ ns: UInt64?) -> String {
    guard let ns else { return "—" }
    let value = Double(ns)
    if ns < 1_000 { return "\(ns) ns" }
    if ns < 1_000_000 { return String(format: "%.1f µs", value / 1e3) }
    if ns < 1_000_000_000 { return String(format: "%.2f ms", value / 1e6) }
    return String(format: "%.3f s", value / 1e9)
}

enum Order: String, CaseIterable {
    case time = "Ordem original", cost = "Maior duração", own = "Tempo próprio", name = "Nome"
}

@MainActor
final class Browser: ObservableObject {
    @Published var inspector = true
    @Published var directory: URL
    @Published var sources: [Source] = []
    @Published var current: URL?
    @Published var capture: Capture?
    @Published var failure: String?
    @Published var loading = false
    @Published var selected: Int?
    @Published var query = "" { didSet { if query != oldValue { filter() } } }
    @Published var errorsOnly = false { didSet { if errorsOnly != oldValue { filter() } } }
    @Published var order = Order.time { didSet { if order != oldValue { filter() } } }
    @Published var visible: [Int] = []
    private var scanID = UUID()
    private var loadID = UUID()
    private let worker = DispatchQueue(label: "dev.aether.traces.read", qos: .userInitiated)

    init() {
        let hint = Bundle.main.url(forResource: "Workspace", withExtension: "txt")
            .flatMap { try? String(contentsOf: $0, encoding: .utf8) }?.trimmingCharacters(in: .whitespacesAndNewlines)
        directory = UserDefaults.standard.url(forKey: "TracesFolder")
            ?? URL(fileURLWithPath: hint ?? NSHomeDirectory()).appendingPathComponent("target/differential")
    }

    func scan() {
        let id = UUID()
        scanID = id
        let folder = directory
        let atStart = current
        worker.async {
            let found = Source.discover(folder)
            DispatchQueue.main.async {
                guard self.scanID == id else { return }
                self.sources = found
                guard atStart == self.current else { return }
                if let url = self.current ?? found.first?.url { self.open(url) }
            }
        }
    }

    func chooseFolder() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.prompt = "Selecionar pasta"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        directory = url
        UserDefaults.standard.set(url, forKey: "TracesFolder")
        current = nil
        capture = nil
        failure = nil
        sources = []
        loadID = UUID()
        loading = false
        scan()
    }

    func chooseFile() {
        let panel = NSOpenPanel()
        panel.prompt = "Abrir captura"
        if panel.runModal() == .OK, let url = panel.url { open(url) }
    }

    func open(_ url: URL) {
        guard url.isFileURL else { return }
        let id = UUID()
        loadID = id
        current = url
        failure = nil
        capture = nil
        if !visible.isEmpty { visible = [] }
        if errorsOnly { errorsOnly = false }
        if !query.isEmpty { query = "" }
        loading = true
        selected = nil
        worker.async {
            let result = Result { try measured("Read capture") { try Capture.load(url) } }
            DispatchQueue.main.async {
                guard self.loadID == id else { return }
                self.loading = false
                switch result {
                case let .success(value):
                    self.capture = value
                    self.filter()
                case let .failure(error):
                    self.failure = ((error as? ReadFailure) ?? .unreadable).text
                }
            }
        }
    }

    func filter() {
        guard let rows = capture?.rows else { return }
        measured("Filter capture") {
            let errors = errorsOnly
            let text = query
            let all = !errors && text.isEmpty
            func includes(_ index: Int) -> Bool {
                (!errors || rows[index].failed) && rows[index].matches(text)
            }
            var ids = all ? Array(rows.indices) : rows.indices.filter(includes)
            switch order {
            case .time: break
            case .cost: ids.sort { rows[$0].duration > rows[$1].duration }
            case .own: ids.sort { (rows[$0].own ?? 0) > (rows[$1].own ?? 0) }
            case .name: ids.sort { rows[$0].name < rows[$1].name }
            }
            visible = ids
            if let selected, rows.indices.contains(selected), all || includes(selected) { return }
            selected = ids.first
        }
    }
}
