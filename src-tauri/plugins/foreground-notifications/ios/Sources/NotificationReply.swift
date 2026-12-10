import Foundation
import UserNotifications
import os

enum NotificationReply {
    static let categoryIdentifier = "message-reply"
    static let actionIdentifier = "reply"

    private static let log = Logger(subsystem: "ai.intern.kim", category: "notification-reply")
    private static let requestTimeout: TimeInterval = 20

    static func registerCategory(on center: UNUserNotificationCenter) {
        let action = UNTextInputNotificationAction(
            identifier: actionIdentifier,
            title: ReplyWords.action,
            options: [],
            textInputButtonTitle: ReplyWords.send,
            textInputPlaceholder: ReplyWords.placeholder
        )
        let category = UNNotificationCategory(
            identifier: categoryIdentifier,
            actions: [action],
            intentIdentifiers: [],
            options: []
        )
        center.getNotificationCategories { registered in
            let others = registered.filter { $0.identifier != categoryIdentifier }
            center.setNotificationCategories(others.union([category]))
        }
    }

    static func typedReply(in response: UNNotificationResponse) -> UNTextInputNotificationResponse? {
        guard response.actionIdentifier == actionIdentifier else { return nil }
        return response as? UNTextInputNotificationResponse
    }

    static func send(
        _ reply: UNTextInputNotificationResponse,
        center: UNUserNotificationCenter,
        completion: @escaping () -> Void
    ) {
        let original = reply.notification.request.content
        let text = reply.userText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            completion()
            return
        }
        guard let input = messageInput(for: original.userInfo, text: text) else {
            log.error("a reply could not be sent: the push named no conversation to answer")
            reportNotSent(text, original: original, center: center, completion: completion)
            return
        }
        guard let credential = AttendanceWidgetStore.credential() else {
            log.error("a reply could not be sent: the app holds no API token")
            reportNotSent(text, original: original, center: center, completion: completion)
            return
        }
        guard let request = sendRequest(input: input, credential: credential) else {
            log.error("a reply could not be sent: the company address could not be read")
            reportNotSent(text, original: original, center: center, completion: completion)
            return
        }
        URLSession.shared.dataTask(with: request) { data, response, error in
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            if (200..<300).contains(status) {
                DispatchQueue.main.async(execute: completion)
                return
            }
            let body = data.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            let cause = error?.localizedDescription ?? ""
            log.error("a reply was not sent: status \(status, privacy: .public) error \(cause, privacy: .public) body \(body, privacy: .private)")
            reportNotSent(text, original: original, center: center, completion: completion)
        }.resume()
    }

    private static func messageInput(for userInfo: [AnyHashable: Any], text: String) -> [String: String]? {
        guard let kind = userInfo["replyKind"] as? String else { return nil }
        switch kind {
        case "group":
            guard let channelID = userInfo["replyConversationID"] as? String, !channelID.isEmpty else { return nil }
            return ["targetType": "channel", "channelID": channelID, "message": text, "sender": "requester"]
        case "dm":
            guard let senderID = userInfo["replySenderID"] as? String, !senderID.isEmpty else { return nil }
            return ["targetType": "directMessage", "personHint": senderID, "message": text]
        case "agent":
            guard let conversationID = userInfo["replyConversationID"] as? String, !conversationID.isEmpty else { return nil }
            return ["targetType": "directMessage", "message": text]
        default:
            return nil
        }
    }

    private static func sendRequest(input: [String: String], credential: AttendanceWidgetCredential) -> URLRequest? {
        guard let url = URL(string: "\(credential.origin)/api/v1/tools/message_send/invoke"),
              let body = try? JSONSerialization.data(withJSONObject: ["input": input]) else { return nil }
        var request = URLRequest(url: url, timeoutInterval: requestTimeout)
        request.httpMethod = "POST"
        request.setValue("Bearer \(credential.token)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = body
        return request
    }

    private static func reportNotSent(
        _ text: String,
        original: UNNotificationContent,
        center: UNUserNotificationCenter,
        completion: @escaping () -> Void
    ) {
        let content = UNMutableNotificationContent()
        content.title = ReplyWords.notSent
        content.body = text
        content.sound = .default
        content.threadIdentifier = original.threadIdentifier
        if let openPath = original.userInfo["openPath"] as? String {
            content.userInfo = ["openPath": openPath]
        }
        let request = UNNotificationRequest(identifier: UUID().uuidString, content: content, trigger: nil)
        center.add(request) { error in
            if let error {
                log.error("the not-sent notice could not be shown: \(error.localizedDescription, privacy: .public)")
            }
            DispatchQueue.main.async(execute: completion)
        }
    }
}

private enum ReplyWords {
    static let action = String(localized: "Reply", bundle: .main)
    static let send = String(localized: "Send", bundle: .main)
    static let placeholder = String(localized: "Message", bundle: .main)
    static let notSent = String(localized: "Not sent", bundle: .main)
}
