// Check user-selected handler and document dispatch without installing anything.
import AppKit
let workspace = NSWorkspace.shared
let file = URL(fileURLWithPath: CommandLine.arguments[1])
let bundle = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Applications/Aether Installer.app")
guard workspace.urlForApplication(toOpen: file)?.standardizedFileURL.path == bundle.path else { exit(2) }
guard NSRunningApplication.runningApplications(withBundleIdentifier: "dev.aether.installer").isEmpty else { exit(3) }
guard workspace.open(file) else { exit(4) }
let end = Date().addingTimeInterval(15)
while Date() < end {
    Thread.sleep(forTimeInterval: 0.2)
    guard let app = NSRunningApplication.runningApplications(withBundleIdentifier: "dev.aether.installer").first,
          app.bundleURL?.path == bundle.path,
          let windows = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]] else { continue }
    let sizes = windows.compactMap { w -> CGFloat? in
        guard w["kCGWindowOwnerPID"] as? pid_t == app.processIdentifier,
              let bounds = w["kCGWindowBounds"] as? [String: CGFloat], bounds["Width"] == 560 else { return nil }
        return bounds["Height"]
    }
    if sizes.count == 1, let height = sizes.first, height > 475 {
        print("Default APK handler, visible review height", height)
        guard app.terminate() else { exit(5) }
        exit(0)
    }
}
exit(6)
