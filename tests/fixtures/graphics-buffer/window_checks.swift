// No app, window server connection, device or Android boot required.
import Foundation

@main
struct WindowChecks {
    static func main() {
        for order: [DisplayReceipt.Signal] in [[.display(42), .gpu(true)], [.gpu(true), .display(42)]] {
            var receipt = DisplayReceipt()
            precondition(receipt.accept(order[0]) == .wait)
            precondition(receipt.accept(order[1]) == .presented(42))
            precondition(receipt.accept(.display(42)) == .fail)
        }
        for invalid: [DisplayReceipt.Signal] in [[.display(42), .gpu(false)], [.gpu(true), .gpu(true)],
                                               [.display(1), .display(2)], [.gpu(true), .display(.nan)]] {
            var receipt = DisplayReceipt()
            precondition(receipt.accept(invalid[0]) == .wait)
            precondition(receipt.accept(invalid[1]) == .fail)
            precondition(receipt.accept(.gpu(true)) == .fail)
        }
        var dropped = DisplayReceipt()
        precondition(dropped.accept(.display(0)) == .wait)
        precondition(dropped.accept(.gpu(true)) == .dropped)
        print("Metal receipt: both callback orders, failed command, late, duplicate, NaN and dropped")
        for scale in [1.0, 2.0] {
            let bounds = CGRect(x: 0, y: 0, width: 600 * scale, height: 400 * scale)
            let view = PresentationArea(bounds: bounds, size: CGSize(width: 1200, height: 1200))!
            precondition(view.rect == CGRect(x: 100 * scale, y: 0, width: 400 * scale, height: 400 * scale))
            precondition(!view.rect.contains(CGPoint(x: 90 * scale, y: 100 * scale)))
            precondition(view.position(CGPoint(x: 300 * scale, y: 300 * scale)) == (16384 << 16 | 32768))
            precondition(view.position(CGPoint(x: -1, y: -1)) == (65535 << 16))
        }
        precondition(PresentationArea(bounds: .zero, size: CGSize(width: 1, height: 1)) == nil)
        print("Coordinates: 1x, 2x, margins, clamping and empty window")
    }
}
