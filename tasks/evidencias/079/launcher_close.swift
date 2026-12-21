// Exercise the AppKit termination contract on a test bundle in target only.
// No activation, accessibility permission, signal or worker termination.
import AppKit

let directory = URL(fileURLWithPath: CommandLine.arguments[1]).resolvingSymlinksInPath()
let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
    .appendingPathComponent("target").resolvingSymlinksInPath()
guard directory.path.hasPrefix(root.path + "/"), directory.pathExtension == "app",
      let pid = pid_t(CommandLine.arguments[2]),
      let launcher = NSRunningApplication(processIdentifier: pid),
      launcher.bundleURL?.resolvingSymlinksInPath().path == directory.path,
      launcher.activationPolicy == .regular else { exit(2) }
guard launcher.terminate() else { exit(3) }
let limit = Date().addingTimeInterval(20)
while !launcher.isTerminated && Date() < limit {
    RunLoop.current.run(until: Date().addingTimeInterval(0.1))
}
guard launcher.isTerminated else { exit(4) }
print("Fixture launcher completed AppKit termination")
