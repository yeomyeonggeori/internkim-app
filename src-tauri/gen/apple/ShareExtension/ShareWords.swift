import SwiftUI

enum ShareWords {
    private static let megabyte = 1024 * 1024

    static func problem(_ problem: ShareItemProblem) -> Text {
        switch problem {
        case let .tooMany(count):
            return Text("You can send up to \(ShareItemLimits.largestCount) at a time. You chose \(count).")
        case let .tooLarge(filename):
            return Text("\(filename) is over \(ShareItemLimits.largestFileBytes / megabyte) MB and cannot be sent.")
        case .unreadable:
            return Text("What you shared could not be read.")
        }
    }

    static func failure(_ failure: ShareFailure) -> Text {
        switch failure {
        case .unreachable:
            return Text("Could not reach Intern Kim. Check your connection and send again.")
        case .signedOut:
            return Text("Your sign-in has ended. Open Intern Kim and sign in again.")
        case .tooLarge:
            return Text("A file is over \(ShareItemLimits.largestFileBytes / megabyte) MB, so it was not sent.")
        case .refused:
            return Text("It was not sent.")
        }
    }

    static func subtitle(of recipient: ShareRecipient, now: Date) -> Text? {
        let elapsed = recipient.lastMessageAt.map { relative($0, now: now) }
        switch recipient.kind {
        case .agent:
            return Text("Ask it to file this or add it as a task")
        case .channel:
            return elapsed.map { Text("Channel · \($0)") } ?? Text("Channel")
        case .person:
            return elapsed.map { Text(verbatim: $0) }
        }
    }

    private static func relative(_ moment: Date, now: Date) -> String {
        let formatter = RelativeDateTimeFormatter()
        formatter.unitsStyle = .full
        return formatter.localizedString(for: min(moment, now), relativeTo: now)
    }
}
