// Development cohort only. Never wake a display or synthesize a receipt.
// RunLoop sleeps until Workspace signals a change or the deadline expires.
import AppKit
import CoreGraphics

let until = Date().addingTimeInterval(10 * 3600)
func available() -> Bool {
    let display = CGMainDisplayID()
    return display != 0 && CGDisplayIsActive(display) != 0 && CGDisplayIsAsleep(display) == 0
}

let center = NSWorkspace.shared.notificationCenter
let observer = center.addObserver(forName: NSWorkspace.screensDidWakeNotification,
                                  object: nil, queue: .main) { _ in
    CFRunLoopStop(CFRunLoopGetMain())
}
defer { center.removeObserver(observer) }
while !available() && Date() < until {
    if CommandLine.arguments.contains("--check") { exit(2) }
    CFRunLoopRunInMode(.defaultMode, max(0, until.timeIntervalSinceNow), false)
}
exit(available() ? 0 : 2)
