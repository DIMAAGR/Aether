import SwiftUI

@main
enum Entry {
    @MainActor static func main() {
        let args = CommandLine.arguments
        if args.count == 3, args[1] == "--check" {
            do {
                let capture = try Capture.load(URL(fileURLWithPath: args[2]))
                let failed = capture.rows.filter(\.failed).count
                print("\(capture.kind) rows=\(capture.rows.count) duration_ns=\(capture.duration.map(String.init) ?? "n/a") failed_rows=\(failed)")
            } catch {
                print("Não foi possível ler a captura.")
                exit(1)
            }
            return
        }
        TracesApp.main()
    }
}

struct TracesApp: App {
    @StateObject private var model = Browser()
    var body: some Scene {
        Window("Aether Traces", id: "traces") {
            Viewer(model: model)
                .onAppear { model.scan() }
                .onOpenURL { model.open($0) }
        }
        .defaultSize(width: 1250, height: 780)
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("Abrir captura…", action: model.chooseFile).keyboardShortcut("o")
                Button("Escolher pasta de capturas…", action: model.chooseFolder)
                    .keyboardShortcut("o", modifiers: [.command, .shift])
            }
            SidebarCommands()
        }
    }
}
