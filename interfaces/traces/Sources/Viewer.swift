import SwiftUI

private let lagoon = Color(red: 0.09, green: 0.61, blue: 0.59)
private let sky = Color(red: 0.25, green: 0.51, blue: 0.95)
private let lilac = Color(red: 0.61, green: 0.38, blue: 0.90)

private func ink(_ span: Span) -> Color {
    if span.failed { return .red }
    switch span.category {
    case "launch": return sky
    case "quickcore": return lagoon
    case "session": return lilac
    default: return [sky, lagoon, lilac, .orange, .indigo][span.category.utf8.reduce(0) { ($0 + Int($1)) % 5 }]
    }
}

struct Viewer: View {
    @ObservedObject var model: Browser

    var body: some View {
        NavigationSplitView {
            VStack(spacing: 0) {
                List(selection: Binding(get: { model.current }, set: { if let url = $0 { model.open(url) } })) {
                    Section("Capturas recentes") {
                        ForEach(model.sources) { item in
                            HStack(spacing: 9) {
                                Image(systemName: "waveform.path.ecg.rectangle").font(.title3)
                                VStack(alignment: .leading, spacing: 3) {
                                    Text(item.display).fontWeight(.medium).lineLimit(1)
                                    Text(item.date, format: .dateTime.day().month().hour().minute().second())
                                        .font(.caption).foregroundStyle(.secondary)
                                }
                            }
                            .padding(.vertical, 5).tag(item.url).help(item.name)
                        }
                    }
                }
                Divider()
                Button(action: model.chooseFolder) {
                    HStack {
                        Image(systemName: "folder")
                        Text(model.directory.lastPathComponent).lineLimit(1).truncationMode(.middle)
                        Spacer()
                        Image(systemName: "chevron.up.chevron.down").font(.caption)
                    }.contentShape(Rectangle())
                }
                .buttonStyle(.plain).padding(14)
                .help("Escolher pasta de capturas")
            }.navigationSplitViewColumnWidth(min: 200, ideal: 224, max: 310)
        } detail: {
            Group {
                if let capture = model.capture {
                    HStack(spacing: 0) {
                        Timeline(model: model, capture: capture)
                        if model.inspector {
                            Divider()
                            Inspector(capture: capture, selected: model.selected)
                                .frame(width: 253)
                                .background(.quaternary.opacity(0.32))
                        }
                    }
                } else if model.loading {
                    ProgressView("Lendo captura…")
                } else {
                    ContentUnavailableView {
                        Label(model.failure == nil ? "Abra uma captura" : "Não foi possível abrir a captura",
                              systemImage: model.failure == nil ? "chart.bar.xaxis" : "exclamationmark.triangle")
                    } description: {
                        Text(model.failure ?? "Escolha um arquivo stages.jsonl ou uma exportação de telemetria v2.")
                    } actions: {
                        Button("Abrir arquivo…", action: model.chooseFile).buttonStyle(.borderedProminent)
                        Button("Escolher pasta…", action: model.chooseFolder)
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .navigationTitle("Aether Traces")
            .navigationSubtitle(model.current?.lastPathComponent ?? "Capturas locais")
            .toolbar {
                ToolbarItemGroup {
                    Button(action: model.chooseFile) { Label("Abrir captura", systemImage: "folder.badge.plus") }
                    Button(action: model.scan) { Label("Atualizar", systemImage: "arrow.clockwise") }
                        .keyboardShortcut("r")
                    Button {
                        if let file = model.current { NSWorkspace.shared.activateFileViewerSelecting([file]) }
                    } label: { Label("Mostrar no Finder", systemImage: "magnifyingglass.circle") }
                    .disabled(model.current == nil)
                    Button { model.inspector.toggle() } label: { Label("Detalhes", systemImage: "sidebar.right") }
                        .keyboardShortcut("i", modifiers: [.command, .option])
                }
            }
        }
        .frame(minWidth: 1050, minHeight: 600)
        .dropDestination(for: URL.self) { files, _ in
            guard let file = files.first, file.isFileURL else { return false }
            model.open(file)
            return true
        }
    }
}

private struct Timeline: View {
    @ObservedObject var model: Browser
    let capture: Capture

    var body: some View {
        let scale = capture.duration ?? capture.rows.map(\.duration).max() ?? 0
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    VStack(alignment: .leading, spacing: 5) {
                        Text(capture.title).font(.title2.weight(.semibold))
                        Text(capture.process ?? model.current.map { Source(url: $0, date: Date()).display } ?? "")
                            .foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer()
                    VStack(alignment: .trailing, spacing: 2) {
                        Text(elapsed(scale)).font(.system(size: 23, weight: .semibold, design: .rounded))
                            .monospacedDigit()
                        Text(capture.aggregate ? "Maior total" : "Intervalo observado").font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
                HStack(spacing: 15) {
                    Label("\(capture.rows.count) registros", systemImage: "list.bullet.rectangle")
                    if let loss = capture.loss { Text("\(loss) perdidos") }
                    if let discarded = capture.discarded { Text("\(discarded) descartados") }
                    if capture.partial { Label("Parcial", systemImage: "exclamationmark.triangle").foregroundStyle(.orange) }
                    if capture.filtered == true { Text("Filtrada") }
                }
                .font(.callout).foregroundStyle(.secondary)
                HStack(spacing: 10) {
                    HStack {
                        Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                        TextField("Buscar etapa, módulo ou PID", text: $model.query)
                            .textFieldStyle(.plain)
                        if !model.query.isEmpty {
                            Button { model.query = "" } label: { Image(systemName: "xmark.circle.fill") }
                                .buttonStyle(.plain)
                        }
                    }.padding(7).background(.quaternary.opacity(0.65), in: RoundedRectangle(cornerRadius: 7))
                    if capture.kind != "stages" { Toggle("Erros", isOn: $model.errorsOnly).toggleStyle(.button) }
                    Picker("Ordenar", selection: $model.order) {
                        ForEach(Order.allCases, id: \.self) { Text($0.rawValue) }
                    }
                    .labelsHidden().fixedSize()
                }
            }.padding(18)
            Divider()
            GeometryReader { bounds in
                let labelWidth = min(300, max(158, bounds.size.width * 0.33))
                VStack(spacing: 0) {
                    HStack(spacing: 10) {
                        Text("Nome").frame(width: labelWidth, alignment: .leading)
                        HStack(spacing: 1) {
                            Text("0")
                            Spacer()
                            Text(elapsed(scale / 2))
                            Spacer()
                            Text(elapsed(scale))
                        }
                        Text(capture.aggregate ? "Total" : "Duração").frame(width: 85, alignment: .trailing)
                    }
                    .font(.caption.weight(.medium)).foregroundStyle(.secondary).padding(.horizontal, 16)
                    .padding(.vertical, 9).background(.quaternary.opacity(0.3))
                    Divider()
                    if model.visible.isEmpty {
                        ContentUnavailableView.search(text: model.query).frame(maxHeight: .infinity)
                    } else {
                        List(model.visible, id: \.self, selection: $model.selected) { index in
                            let row = capture.rows[index]
                            HStack(spacing: 10) {
                                HStack(spacing: 7) {
                                    Circle().fill(ink(row)).frame(width: 7, height: 7)
                                    Text(row.name).lineLimit(1).truncationMode(.middle)
                                        .font(.system(size: 12, weight: .medium, design: .monospaced))
                                }.frame(width: labelWidth, alignment: .leading)
                                GeometryReader { area in
                                    let unit = area.size.width / CGFloat(max(1, scale))
                                    let start = min(max(0, area.size.width - 3), CGFloat(row.offset ?? 0) * unit)
                                    let length = min(max(0, area.size.width - start), max(3, CGFloat(row.duration) * unit))
                                    ZStack(alignment: .leading) {
                                        HStack {
                                            ForEach(0..<5) { i in
                                                if i > 0 { Spacer(minLength: 0) }
                                                Rectangle().fill(.secondary.opacity(0.2)).frame(width: 1)
                                            }
                                        }
                                        RoundedRectangle(cornerRadius: 3).fill(ink(row).gradient)
                                            .frame(width: length, height: 13).offset(x: start)
                                    }.frame(height: area.size.height)
                                }.frame(height: 27)
                                Text(elapsed(row.duration)).font(.callout.monospacedDigit())
                                    .frame(width: 85, alignment: .trailing)
                            }
                            .help(row.name + " · " + elapsed(row.duration)).tag(index)
                            .accessibilityElement(children: .combine)
                        }.listStyle(.inset).alternatingRowBackgrounds()
                    }
                }
            }
            Divider()
            HStack {
                Text("\(model.visible.count) de \(capture.rows.count)")
                Spacer()
                Text(capture.aggregate ? "Barras por tempo acumulado" : "Posição relativa ao primeiro evento")
            }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 16).padding(.vertical, 9)
        }
    }
}

private struct Inspector: View {
    let capture: Capture
    let selected: Int?

    @ViewBuilder private func field(_ title: String, _ text: String?) -> some View {
        if let text {
            HStack(alignment: .firstTextBaseline) {
                Text(title).foregroundStyle(.secondary)
                Spacer()
                Text(text).monospacedDigit().multilineTextAlignment(.trailing)
            }.font(.callout)
        }
    }

    var body: some View {
        ScrollView {
            if let selected, capture.rows.indices.contains(selected) {
                let item = capture.rows[selected]
                VStack(alignment: .leading, spacing: 12) {
                    Label("Detalhes", systemImage: "scope").font(.headline)
                    Text(item.name).font(.system(.title3, design: .monospaced).weight(.semibold))
                        .foregroundStyle(ink(item)).fixedSize(horizontal: false, vertical: true)
                    if let module = item.module { Text(module).font(.callout) }
                    Divider()
                    if let offset = item.offset { field("Início", elapsed(offset)) }
                    field(capture.aggregate ? "Total" : "Duração", elapsed(item.duration))
                    field("Tempo próprio", elapsed(item.own))
                    if let max = item.max { field("Máximo", elapsed(max)) }
                    if let cpu = item.cpu { field("CPU", elapsed(cpu)) }
                    if let wait = item.wait { field("Espera", elapsed(wait)) }
                    if let critical = item.critical { field("Caminho crítico", elapsed(critical)) }
                    field("Bytes", String(item.bytes))
                    field("Alocações", item.allocations.map(String.init))
                    field("Chamadas", item.calls.map(String.init))
                    field("Erros", item.errors.map(String.init))
                    field("Resultado", item.outcome)
                    Divider()
                    field("PID", String(item.pid))
                    field("Thread", item.thread.map(String.init))
                    field("Trace", item.trace.map(String.init))
                    field("Span", item.span.map(String.init))
                    field("Pai", item.parent.map(String.init))
                    if let file = item.file {
                        Text(file + (item.line.map { " · \($0)" } ?? ""))
                            .font(.system(.caption, design: .monospaced)).foregroundStyle(.secondary)
                    }
                    if capture.session != nil || capture.mode != nil {
                        Divider()
                        field("Sessão", capture.session)
                        field("Geração", capture.generation.map(String.init))
                        field("Modo", capture.mode)
                    }
                    Button("Copiar nome") {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(item.name, forType: .string)
                    }
                }.padding(17).textSelection(.enabled)
            } else {
                Text("Selecione um registro").foregroundStyle(.secondary).padding()
            }
        }
    }
}
