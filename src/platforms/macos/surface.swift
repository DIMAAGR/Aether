// One presentation endpoint per lease. The caller owns admission, geometry,
// synchronization and frame order. AppKit never grants input or Android focus.
import AppKit
import QuartzCore

@MainActor
final class MacSurface {
    enum Failure: Error { case invalidBuffer, revoked, unavailable }
    private var window: NSWindow?
    private var content: CALayer?
    private var revoked = false

    // The caller supplies a synchronized, immutable copy, never a live mapping.
    // CGDataProvider retains it until Core Animation releases the image.
    func submit(_ bytes: Data, width: Int, height: Int, stride: Int,
                opaque: Bool, scale: CGFloat, title: String) throws {
        guard !revoked else { throw Failure.revoked }
        guard (1...8192).contains(width), (1...8192).contains(height),
              (width...8192).contains(stride), bytes.count == stride * 4 * height,
              (0.25...8).contains(scale),
              let provider = CGDataProvider(data: bytes as CFData),
              let space = CGColorSpace(name: CGColorSpace.sRGB) else {
            throw Failure.invalidBuffer
        }
        let alpha: CGImageAlphaInfo = opaque ? .noneSkipLast : .premultipliedLast
        let info = CGBitmapInfo.byteOrder32Big.union(CGBitmapInfo(rawValue: alpha.rawValue))
        guard let image = CGImage(width: width, height: height, bitsPerComponent: 8,
                                  bitsPerPixel: 32, bytesPerRow: stride * 4, space: space,
                                  bitmapInfo: info, provider: provider, decode: nil,
                                  shouldInterpolate: false, intent: .defaultIntent) else {
            throw Failure.invalidBuffer
        }
        let size = NSSize(width: CGFloat(width) / scale, height: CGFloat(height) / scale)
        let target = window ?? NSWindow(contentRect: NSRect(origin: .zero, size: size),
                                       styleMask: [.titled], backing: .buffered, defer: true)
        target.isReleasedWhenClosed = false
        target.title = title
        target.setContentSize(size)
        guard let view = target.contentView else { throw Failure.unavailable }
        view.wantsLayer = true
        guard let backing = view.layer else { throw Failure.unavailable }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let layer = content ?? CALayer()
        if content == nil {
            backing.addSublayer(layer)
            content = layer
        }
        layer.frame = view.bounds
        layer.contentsScale = scale
        layer.contents = image
        CATransaction.commit()
        if window == nil {
            window = target
            target.center()
            target.orderFrontRegardless()
        }
    }

    // Visibility is not a presentation fence or a producer acknowledgement.
    var visible: Bool { window?.occlusionState.contains(.visible) == true }

    func revoke() {
        revoked = true
        content?.contents = nil
        content?.removeFromSuperlayer()
        content = nil
        window?.close()
        window = nil
    }
}
