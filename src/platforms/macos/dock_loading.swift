import AppKit

/// Only the process owning the regular Dock entry starts this indicator.
@MainActor
final class DockLoading: NSObject {
    private var attention: Int?
    private var animation: Timer?

    func begin() {
        guard NSApp.activationPolicy() == .regular,
              !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else { return }
        NotificationCenter.default.addObserver(self, selector: #selector(update),
            name: NSApplication.didBecomeActiveNotification, object: NSApp)
        NotificationCenter.default.addObserver(self, selector: #selector(update),
            name: NSApplication.didResignActiveNotification, object: NSApp)
        update()
    }

    // Native attention ends on activation. Animate inside the tile only
    // while the launcher is foreground and the first frame is outstanding.
    @objc private func update() {
        clear()
        guard NSApp.isActive else {
            attention = NSApp.requestUserAttention(.criticalRequest)
            return
        }
        let tile = NSApp.dockTile
        let canvas = NSView(frame: NSRect(origin: .zero, size: tile.size))
        let icon = NSImageView(image: NSApp.applicationIconImage)
        icon.imageScaling = .scaleProportionallyUpOrDown
        icon.frame = NSRect(x: 0, y: 0, width: tile.size.width, height: tile.size.height * 0.84)
        canvas.addSubview(icon)
        tile.contentView = canvas
        let start = ProcessInfo.processInfo.systemUptime
        animation = Timer.scheduledTimer(withTimeInterval: 1.0 / 24, repeats: true) { _ in
            MainActor.assumeIsolated {
                let tile = NSApp.dockTile
                let t = ProcessInfo.processInfo.systemUptime - start
                icon.setFrameOrigin(NSPoint(x: 0, y: abs(sin(t * 4.5)) * tile.size.height * 0.16))
                tile.display()
            }
        }
    }

    private func clear() {
        if let attention {
            NSApp.cancelUserAttentionRequest(attention)
            self.attention = nil
        }
        if let animation {
            animation.invalidate()
            self.animation = nil
            NSApp.dockTile.contentView = nil
            NSApp.dockTile.display()
        }
    }

    func end() {
        NotificationCenter.default.removeObserver(self)
        clear()
    }
}
