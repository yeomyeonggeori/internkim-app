import Foundation

enum ShareRecipientKind: String, Codable {
    case agent
    case person
    case channel
}

struct ShareListedConversation: Codable, Equatable {
    let conversationID: String
    let kind: ShareRecipientKind
    let name: String
    let personID: String?
    let lastMessageAt: String?
}

struct ShareRecipient: Equatable, Identifiable {
    let kind: ShareRecipientKind
    let name: String
    let conversationID: String?
    let personID: String?
    let lastMessageAt: Date?

    var id: String { conversationID ?? kind.rawValue }

    static func agent(conversationID: String?, lastMessageAt: Date?) -> ShareRecipient {
        ShareRecipient(
            kind: .agent,
            name: String(localized: "internkim"),
            conversationID: conversationID,
            personID: nil,
            lastMessageAt: lastMessageAt
        )
    }

    static func from(_ listed: ShareListedConversation) -> ShareRecipient? {
        let lastMessageAt = listed.lastMessageAt.flatMap(ShareMoment.parsed)
        switch listed.kind {
        case .agent:
            return agent(conversationID: listed.conversationID, lastMessageAt: lastMessageAt)
        case .person:
            guard let personID = listed.personID, !personID.isEmpty else { return nil }
            return ShareRecipient(kind: .person, name: listed.name, conversationID: listed.conversationID, personID: personID, lastMessageAt: lastMessageAt)
        case .channel:
            return ShareRecipient(kind: .channel, name: listed.name, conversationID: listed.conversationID, personID: nil, lastMessageAt: lastMessageAt)
        }
    }
}

enum ShareMoment {
    private static let withFraction: ISO8601DateFormatter = {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return formatter
    }()

    private static let withoutFraction = ISO8601DateFormatter()

    static func parsed(_ written: String) -> Date? {
        withoutFraction.date(from: written) ?? withFraction.date(from: written)
    }
}
