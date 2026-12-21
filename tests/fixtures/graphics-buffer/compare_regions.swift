// Offline only. Normalize pixel centers to the physical reference grid.
// Keep the raw RGB error and the count of changed pixels, even for small deltas.
import Foundation
import CoreGraphics
import ImageIO

enum Invalid: Error { case input }

func pixels(_ path: String, _ width: Int, _ height: Int) throws -> [UInt8] {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
          image.width == width, image.height == height,
          let color = CGColorSpace(name: CGColorSpace.sRGB) else { throw Invalid.input }
    var bytes = [UInt8](repeating: 0, count: width * height * 4)
    try bytes.withUnsafeMutableBytes { storage in
        guard let ctx = CGContext(data: storage.baseAddress, width: width, height: height,
                                  bitsPerComponent: 8, bytesPerRow: width * 4, space: color,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { throw Invalid.input }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    }
    return bytes
}

struct Region: Encodable {
    var referenceFirstRGB: [UInt8] = [], hostedFirstRGB: [UInt8] = []
    var referenceRGB = [0, 0, 0], hostedRGB = [0, 0, 0]
    var count = 0, changed = 0, maximum = 0, absolute = 0
    var referenceInk = 0, hostedInk = 0
    var referenceDark = 0, hostedDark = 0
    var referenceBounds = [1080,2400,0,0], hostedBounds = [1080,2400,0,0]
    mutating func text(_ a: [UInt8], _ i: Int, _ b: [UInt8], _ j: Int, _ x: Int, _ y: Int, neutral: Bool) {
        // Material Light text. Keep geometry separate from the absolute
        // RGB comparison (window shadows and dividers are not glyphs).
        if max(a[i], a[i+1], a[i+2]) < 150 &&
            (!neutral || (a[i] == a[i+1] && a[i] == a[i+2])) {
            referenceDark += 1
            referenceBounds[0] = min(referenceBounds[0], x)
            referenceBounds[1] = min(referenceBounds[1], y)
            referenceBounds[2] = max(referenceBounds[2], x)
            referenceBounds[3] = max(referenceBounds[3], y)
        }
        if max(b[j], b[j+1], b[j+2]) < 150 &&
            (!neutral || (b[j] == b[j+1] && b[j] == b[j+2])) {
            hostedDark += 1
            hostedBounds[0] = min(hostedBounds[0], x)
            hostedBounds[1] = min(hostedBounds[1], y)
            hostedBounds[2] = max(hostedBounds[2], x)
            hostedBounds[3] = max(hostedBounds[3], y)
        }
    }
    mutating func add(_ a: [UInt8], _ i: Int, _ b: [UInt8], _ j: Int) {
        if count == 0 {
            referenceFirstRGB = Array(a[i..<(i+3)])
            hostedFirstRGB = Array(b[j..<(j+3)])
        }
        var delta = 0, ref = 0, host = 0
        for k in 0..<3 {
            referenceRGB[k] += Int(a[i+k])
            hostedRGB[k] += Int(b[j+k])
            let d = abs(Int(a[i+k]) - Int(b[j+k]))
            absolute += d
            delta = max(delta, d)
            ref = max(ref, abs(Int(a[i+k]) - Int(a[k])))
            host = max(host, abs(Int(b[j+k]) - Int(b[k])))
        }
        count += 1
        if delta > 0 { changed += 1 }
        if ref > 32 { referenceInk += 1 }
        if host > 32 { hostedInk += 1 }
        maximum = max(maximum, delta)
    }
}

let args = CommandLine.arguments
guard args.count == 5 else { throw Invalid.input }
let width: Int, height: Int
switch args[4] {
case "1080x2400": (width, height) = (1080, 2400)
case "1200x2667": (width, height) = (1200, 2667)
default: throw Invalid.input
}
let a = try pixels(args[2], 1080, 2400)
let b = try pixels(args[3], width, height)
var stats = [Region(), Region(), Region()]
for y in 0..<2400 {
    let row = (2*y+1) * height / 4800
    for x in 0..<1080 {
        let col = (2*x+1) * width / 2160
        let zone: Int
        switch args[1] {
        case "hello": zone = (1100..<1300).contains(y) ? 1 : 0
        case "counter": zone = (1081..<1193).contains(y) ? 1 : (1193..<1330).contains(y) ? 2 : 0
        case "input": zone = (1079..<1203).contains(y) ? 1 : (1203..<1321).contains(y) ? 2 : 0
        case "layout": zone = y < 156 ? 1 : (42..<1038).contains(x) && (177..<2379).contains(y) ? 2 : 0
        default: throw Invalid.input
        }
        let i = 4*(y*1080+x), j = 4*(row*width+col)
        stats[zone].add(a, i, b, j)
        // ScrollView thumb at the trailing edge and the Android system
        // gesture indicator are not glyphs. Keep their full RGB deltas in
        // the viewport above. Both masks are in reference dp at 420 dpi.
        let decoration = args[1] == "layout" && zone == 2 &&
            (x >= 1038 - 16 || y >= 2400 - 63) // trailing 6dp, bottom 24dp
        // Input glyphs are neutral. Keep the independent teal caret and
        // active underline in RGB, outside the glyph bounding box.
        if !decoration { stats[zone].text(a, i, b, j, x, y, neutral: args[1] == "input") }
    }
}
FileHandle.standardOutput.write(try JSONEncoder().encode(stats))
