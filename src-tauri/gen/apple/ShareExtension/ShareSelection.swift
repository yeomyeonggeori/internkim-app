struct ShareSelection: Equatable {
    private(set) var recipients: [ShareRecipient] = []

    var isEmpty: Bool { recipients.isEmpty }

    var count: Int { recipients.count }

    func contains(_ recipient: ShareRecipient) -> Bool {
        recipients.contains { $0.id == recipient.id }
    }

    mutating func toggle(_ recipient: ShareRecipient) {
        guard contains(recipient) else {
            recipients.append(recipient)
            return
        }
        recipients.removeAll { $0.id == recipient.id }
    }

    mutating func remove(_ identifiers: [String]) {
        let removed = Set(identifiers)
        recipients.removeAll { removed.contains($0.id) }
    }
}
