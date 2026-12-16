// Test-only, run on recorded APK drawables and pinned AVD images, never the screen.
import Foundation
import Vision

var lines: [[String]] = []
for path in CommandLine.arguments.dropFirst() {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .fast
    request.usesLanguageCorrection = false
    request.recognitionLanguages = ["en-US", "pt-BR"]
    do {
        try VNImageRequestHandler(url: URL(fileURLWithPath: path)).perform([request])
        lines.append((request.results ?? []).compactMap { $0.topCandidates(1).first?.string })
    } catch {
        FileHandle.standardError.write(Data("Vision: \(error)\n".utf8))
        exit(1)
    }
}
FileHandle.standardOutput.write(try JSONEncoder().encode(lines))
