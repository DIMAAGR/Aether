// The notifications of the Android app, shown under the name and the icon of
// its launcher. The Core sends one line for each. macOS asks the user once,
// the first time the app has something to show.
import AppKit
import UserNotifications

@MainActor
final class Notices: NSObject, UNUserNotificationCenterDelegate {
    // The Core numbers from 1 in each session, and the Mac keeps what an
    // earlier one left. A notification of another session only opens the app.
    private nonisolated static let session = "notice-\(UUID().uuidString)-"
    private var last: Task<Void, Never>?
    private var sticky: Set<String> = []
    private var categories: [String: UNNotificationCategory] = [:]
    /// Aether reads here what macOS lets this app show. Only its own launcher
    /// can ask, and the answer is as old as the last time it ran.
    private static let blocked = "AetherNoticesBlocked"
    // The Mac's side, apart so that the order can be checked without it.
    var post: @MainActor (Notice, Set<UNNotificationCategory>) async -> Void = Notices.show
    var withdraw: @MainActor ([String]) -> Void = Notices.remove
    var opened: () -> Void = {}
    /// The number of the notification and 0 for a tap, 1 for a dismissal or
    /// 2 and up for its buttons.
    var answered: (UInt64, UInt8) -> Void = { _, _ in }

    struct Notice: Equatable {
        let id: String
        let alert: Bool
        let sticky: Bool
        let title: String
        let text: String
        let buttons: [String]

        // AETHER_NOTICE <id> <alert> <sticky> -<title> -<text> -<button>…,
        // texts in hex.
        init?(_ line: String) {
            let fields = line.split(separator: " ", omittingEmptySubsequences: false)
            guard (6...9).contains(fields.count), fields[0] == "AETHER_NOTICE", let number = UInt64(fields[1]),
                  let title = Self.text(fields[4]), let text = Self.text(fields[5]) else { return nil }
            (id, alert, sticky) = (Notices.session + "\(number)", fields[2] == "1", fields[3] == "1")
            (self.title, self.text) = (title, text)
            buttons = fields[6...].compactMap(Self.text)
            if buttons.count != fields.count - 6 { return nil }
        }

        private static func text(_ field: Substring) -> String? {
            guard field.first == "-", field.utf8.count % 2 == 1, field.utf8.count < 8192 else { return nil }
            var bytes: [UInt8] = []
            var rest = field.dropFirst()
            while !rest.isEmpty {
                guard let byte = UInt8(rest.prefix(2), radix: 16) else { return nil }
                bytes.append(byte)
                rest = rest.dropFirst(2)
            }
            return String(validating: bytes, as: UTF8.self)
        }
    }

    /// Whether the line was about a notification.
    func receive(_ line: String) -> Bool {
        if let notice = Notice(line) {
            if notice.sticky { sticky.insert(notice.id) } else { sticky.remove(notice.id) }
            // Every notification says when it was dismissed.
            categories[notice.id] = UNNotificationCategory(
                identifier: notice.id,
                actions: notice.buttons.enumerated().map {
                    UNNotificationAction(identifier: "button-\($0.offset + 2)", title: $0.element)
                },
                intentIdentifiers: [], options: .customDismissAction)
            let known = Set(categories.values)
            follow { [post] in await post(notice, known) }
            return true
        }
        let fields = line.split(separator: " ")
        guard let first = fields.first, first.hasPrefix("AETHER_NOTICE") else { return false }
        if first == "AETHER_NOTICE_END", fields.count == 2, let number = UInt64(fields[1]) {
            let id = Self.session + "\(number)"
            sticky.remove(id)
            categories[id] = nil
            follow { [withdraw] in withdraw([id]) }
        }
        return true
    }

    /// Notes whether the user turned the app off in the settings of macOS.
    func check() {
        follow { await Self.note() }
    }

    private static func note() async {
        let status = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
        if status == .denied {
            UserDefaults.standard.set(true, forKey: blocked)
        } else {
            UserDefaults.standard.removeObject(forKey: blocked)
        }
    }

    /// What the app kept up leaves with it. The rest stays in the Mac.
    func end() async {
        let ids = Array(sticky)
        sticky = []
        if !ids.isEmpty { follow { [withdraw] in withdraw(ids) } }
        // An unanswered question of macOS does not hold the launcher. A task
        // group would wait for it, because waiting for a task has no cancel.
        let (first, done) = AsyncStream<Void>.makeStream()
        let pending = last
        Task { await pending?.value; done.finish() }
        let limit = Task { try? await Task.sleep(for: .seconds(1)); done.finish() }
        for await _ in first {}
        limit.cancel()
    }

    // One at a time, in the order of the Core.
    private func follow(_ step: @escaping @MainActor () async -> Void) {
        let before = last
        last = Task {
            await before?.value
            await step()
        }
    }

    private static func remove(_ ids: [String]) {
        let center = UNUserNotificationCenter.current()
        center.removePendingNotificationRequests(withIdentifiers: ids)
        center.removeDeliveredNotifications(withIdentifiers: ids)
    }

    private static func show(_ notice: Notice, _ known: Set<UNNotificationCategory>) async {
        let center = UNUserNotificationCenter.current()
        do {
            let allowed = try await center.requestAuthorization(options: [.alert, .sound])
            await note()
            guard allowed else { return }
            center.setNotificationCategories(known)
            let content = UNMutableNotificationContent()
            content.title = notice.title
            content.body = notice.text
            content.categoryIdentifier = notice.id
            content.interruptionLevel = notice.alert ? .active : .passive
            content.sound = notice.alert ? .default : nil
            try await center.add(UNNotificationRequest(identifier: notice.id, content: content, trigger: nil))
        } catch {
            try? FileHandle.standardError.write(contentsOf: Data("notificação não exibida: \(error)\n".utf8))
        }
    }

    // The launcher is the active app while its window is in front.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        notification.request.content.interruptionLevel == .passive ? [.list] : [.banner, .list, .sound]
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse
    ) async {
        let id = response.notification.request.identifier
        let action = response.actionIdentifier
        let number = id.hasPrefix(Self.session) ? UInt64(id.dropFirst(Self.session.count)) : nil
        await MainActor.run {
            if action == UNNotificationDefaultActionIdentifier { opened() }
            guard let number else { return }
            switch action {
            case UNNotificationDefaultActionIdentifier:
                answered(number, 0)
            case UNNotificationDismissActionIdentifier:
                answered(number, 1)
            default:
                if let button = UInt8(action.dropFirst("button-".count)), (2...4).contains(button) {
                    answered(number, button)
                }
            }
        }
    }
}
