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
guard args.count == 4 else { throw Invalid.input }
let a = try pixels(args[2], 1080, 2400)
let b = try pixels(args[3], 1200, 2667)
var stats = [Region(), Region(), Region()]
for y in 0..<2400 {
    let row = (2*y+1) * 2667 / 4800
    for x in 0..<1080 {
        let col = (2*x+1) * 1200 / 2160
        let zone: Int
        switch args[1] {
        case "hello": zone = (1100..<1300).contains(y) ? 1 : 0
        case "counter": zone = (1081..<1193).contains(y) ? 1 : (1193..<1330).contains(y) ? 2 : 0
        case "input": zone = (1079..<1203).contains(y) ? 1 : (1203..<1321).contains(y) ? 2 : 0
        case "layout": zone = y < 156 ? 1 : (42..<1038).contains(x) && (177..<2379).contains(y) ? 2 : 0
        default: throw Invalid.input
        }
        stats[zone].add(a, 4*(y*1080+x), b, 4*(row*1200+col))
    }
}
FileHandle.standardOutput.write(try JSONEncoder().encode(stats))
