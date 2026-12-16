// Test-only, run on recorded APK drawables and pinned AVD images, never the screen.
import Foundation
import Vision

var lines: [[String]] = []
let caret = CommandLine.arguments.dropFirst().first == "--caret"
for path in CommandLine.arguments.dropFirst(caret ? 2 : 1) {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .fast
    request.usesLanguageCorrection = false
    request.recognitionLanguages = ["en-US", "pt-BR"]
    do {
        let url = URL(fileURLWithPath: path)
        let reader = caret ? try VNImageRequestHandler(cgImage: excludingCaret(url)) : VNImageRequestHandler(url: url)
        try reader.perform([request])
        lines.append((request.results ?? []).compactMap { $0.topCandidates(1).first?.string })
    } catch {
        FileHandle.standardError.write(Data("Vision: \(error)\n".utf8))
        exit(1)
    }
}
FileHandle.standardOutput.write(try JSONEncoder().encode(lines))

// Only a secondary OCR input for the signed Material Light Input fixture.
// Preserve the raw drawable for the pixel oracle. Reject ambiguous shapes or
// any neutral pixels within the coloured rectangle, including a real letter.
func excludingCaret(_ url: URL) throws -> CGImage {
    let bad = CocoaError(.fileReadCorruptFile)
    guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
          image.width == 1200, image.height == 2667,
          let color = CGColorSpace(name: CGColorSpace.sRGB),
          let context = CGContext(data: nil, width: 1200, height: 2667, bitsPerComponent: 8,
                                  bytesPerRow: 4800, space: color,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
          let pixels = context.data?.assumingMemoryBound(to: UInt8.self) else { throw bad }
    context.draw(image, in: CGRect(x: 0, y: 0, width: 1200, height: 2667))
    var left = 1200, right = 0, top = 2667, bottom = 0, count = 0
    // Exclude the underline below the glyphs from detection.
    for y in 1334..<1440 {
        for x in 0..<1200 {
            let i = 4 * (1200*y + x)
            guard pixels[i] < 20, (115...145).contains(pixels[i+1]),
                  (105...140).contains(pixels[i+2]) else { continue }
            left = min(left,x); right = max(right,x)
            top = min(top,y); bottom = max(bottom,y)
            count += 1
        }
    }
    guard (3...7).contains(right-left+1), (65...80).contains(bottom-top+1),
          count == (right-left+1)*(bottom-top+1) else { throw bad }
    for y in top...bottom {
        for x in left...right {
            let i = 4 * (1200*y + x)
            pixels[i] = 250; pixels[i+1] = 250; pixels[i+2] = 250
        }
    }
    guard let result = context.makeImage() else { throw bad }
    return result
}
