import Foundation

struct ShareDestinationList: Equatable {
    let agent: ShareRecipient
    let recent: [ShareRecipient]

    init(listed: [ShareListedConversation]) {
        let recipients = listed.compactMap(ShareRecipient.from)
        agent = recipients.first { $0.kind == .agent } ?? .agent(conversationID: nil, lastMessageAt: nil)
        recent = Self.newestFirst(recipients.filter { $0.kind != .agent })
    }

    func matching(_ query: String) -> ShareSearchResult {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return ShareSearchResult(showsAgent: true, recent: recent) }
        return ShareSearchResult(
            showsAgent: agent.name.localizedStandardContains(trimmed),
            recent: recent.filter { $0.name.localizedStandardContains(trimmed) }
        )
    }

    func recipient(conversationID: String) -> ShareRecipient? {
        ([agent] + recent).first { $0.conversationID == conversationID }
    }

    private static func newestFirst(_ recipients: [ShareRecipient]) -> [ShareRecipient] {
        recipients.enumerated().sorted { left, right in
            switch (left.element.lastMessageAt, right.element.lastMessageAt) {
            case let (leftMoment?, rightMoment?) where leftMoment != rightMoment:
                return leftMoment > rightMoment
            case (.some, .none):
                return true
            case (.none, .some):
                return false
            default:
                return left.offset < right.offset
            }
        }.map(\.element)
    }
}

struct ShareSearchResult: Equatable {
    let showsAgent: Bool
    let recent: [ShareRecipient]

    var isEmpty: Bool { !showsAgent && recent.isEmpty }
}
