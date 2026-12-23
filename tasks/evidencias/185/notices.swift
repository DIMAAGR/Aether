// Runs the launcher's side of the notifications against a list, not the Mac.
import Foundation

@main
struct NoticesCheck {
    @MainActor static func main() async {
        var shown: [String] = []
        let notices = Notices()
        notices.post = { notice, _ in shown.removeAll { $0 == notice.id }; shown.append(notice.id) }
        notices.withdraw = { ids in shown.removeAll(where: ids.contains) }
        func line(_ id: Int, sticky: Bool) -> String { "AETHER_NOTICE \(id) 1 \(sticky ? 1 : 0) -54 -" }
        func left() -> [String] { shown.map { String($0.split(separator: "-").last!) } }
        for (id, sticky) in [(1, true), (2, false), (3, true), (4, true)] {
            precondition(notices.receive(line(id, sticky: sticky)))
        }
        // The app takes one back, and lets go of another that it kept up.
        precondition(notices.receive("AETHER_NOTICE_END 3") && notices.receive(line(4, sticky: false)))
        await notices.end()
        precondition(left() == ["2", "4"], "\(left())")
        // Nothing is kept for the next session of the same launcher.
        await notices.end()
        precondition(left() == ["2", "4"] && !notices.receive("AETHER_FIRST_FRAME"))
        // A question of macOS without an answer does not hold the launcher.
        notices.post = { _, _ in try? await Task.sleep(for: .seconds(60)) }
        precondition(notices.receive(line(5, sticky: true)))
        let start = ContinuousClock.now
        await notices.end()
        precondition(ContinuousClock.now - start < .seconds(3))
        print("Sticky, ordinary, withdrawn, released and unanswered notices checked")
    }
}
