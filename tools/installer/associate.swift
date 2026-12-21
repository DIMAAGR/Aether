// Run only on explicit request, outside the app's launch and install paths.
import AppKit
import UniformTypeIdentifiers

guard CommandLine.arguments.count == 3, let type = UTType(filenameExtension: "apk"),
      type.preferredFilenameExtension?.lowercased() == "apk" else { exit(2) }
let app = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true).standardizedFileURL
let workspace = NSWorkspace.shared
func verify() -> Bool {
    let current = workspace.urlForApplication(toOpen: type)
    print(type.identifier, current?.lastPathComponent ?? "—")
    return current?.standardizedFileURL == app
}
if verify() { exit(0) }
guard CommandLine.arguments[1] == "--set-default",
      Bundle(url: app)?.bundleIdentifier == "dev.aether.installer" else { exit(3) }
workspace.setDefaultApplication(at: app, toOpen: type) { error in
    if let error { print(error.localizedDescription); exit(4) }
    exit(verify() ? 0 : 5)
}
RunLoop.main.run()
