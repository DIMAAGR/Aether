// Offline lab reference. Match the app-script's sRGB RGBA pixel digest.
import Foundation
import CoreGraphics
import ImageIO
import CryptoKit

let arguments = CommandLine.arguments
guard arguments.count == 6,
      let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: arguments[1]) as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
      let x = Int(arguments[2]), let y = Int(arguments[3]), let w = Int(arguments[4]), let h = Int(arguments[5]),
      x >= 0, y >= 0, w > 0, h > 0, w <= image.width, h <= image.height,
      x <= image.width - w, y <= image.height - h,
      let crop = image.cropping(to: CGRect(x: x, y: y, width: w, height: h)),
      let space = CGColorSpace(name: CGColorSpace.sRGB)
else { exit(1) }
var pixels = [UInt8](repeating: 0, count: w * h * 4)
let drawn = pixels.withUnsafeMutableBytes { storage -> Bool in
    guard let context = CGContext(data: storage.baseAddress, width: w, height: h, bitsPerComponent: 8,
                                  bytesPerRow: w*4, space: space,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
    context.draw(crop, in: CGRect(x: 0, y: 0, width: w, height: h))
    return true
}
guard drawn else { exit(1) }
print(SHA256.hash(data: pixels).map { String(format: "%02x", $0) }.joined())
