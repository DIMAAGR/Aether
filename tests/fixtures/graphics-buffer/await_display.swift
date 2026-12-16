// Development cohort only. Never wake a display or synthesize a receipt.
// A wake notification can precede display activation or be missed in a CLI.
// Bound the fallback check without keeping the Mac awake.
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
    CFRunLoopRunInMode(.defaultMode, min(60, max(0, until.timeIntervalSinceNow)), false)
}
exit(available() ? 0 : 2)
