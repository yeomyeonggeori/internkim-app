enum ShareDeliveryConclusion: Equatable {
    case allSent
    case failed(ShareFailure, sentCount: Int)
    case mayHaveBeenSent(sentCount: Int)
}

struct ShareDeliveryRound: Equatable {
    let order: [String]
    private(set) var outcomes: [String: ShareSendOutcome] = [:]
    private(set) var stoppedBy: ShareFailure?

    init(checked: [String], alreadySent: Set<String>) {
        var seen: Set<String> = []
        order = checked.filter { !alreadySent.contains($0) && seen.insert($0).inserted }
    }

    var next: String? {
        guard stoppedBy == nil else { return nil }
        return order.first { outcomes[$0] == nil }
    }

    var sent: [String] {
        order.filter { outcomes[$0] == .sent }
    }

    var unsent: [String] {
        order.filter { outcomes[$0] != .sent }
    }

    var finishedCount: Int {
        outcomes.count
    }

    mutating func record(_ outcome: ShareSendOutcome, for recipient: String) {
        guard order.contains(recipient), outcomes[recipient] == nil, stoppedBy == nil else { return }
        outcomes[recipient] = outcome
        guard case let .notSent(failure) = outcome, Self.stopsTheRest(failure) else { return }
        stoppedBy = failure
    }

    var conclusion: ShareDeliveryConclusion? {
        guard next == nil else { return nil }
        guard !unsent.isEmpty else { return .allSent }
        let sentCount = sent.count
        if order.contains(where: { outcomes[$0] == .mayHaveBeenSent }) {
            return .mayHaveBeenSent(sentCount: sentCount)
        }
        guard let failure = stoppedBy ?? firstFailure else { return nil }
        return .failed(failure, sentCount: sentCount)
    }

    private var firstFailure: ShareFailure? {
        order.lazy.compactMap { recipient -> ShareFailure? in
            guard case let .notSent(failure) = self.outcomes[recipient] else { return nil }
            return failure
        }.first
    }

    private static func stopsTheRest(_ failure: ShareFailure) -> Bool {
        failure == .unreachable || failure == .signedOut
    }
}
