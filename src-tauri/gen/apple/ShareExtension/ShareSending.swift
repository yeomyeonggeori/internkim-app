import Foundation

enum SharePhase: Equatable {
    case composing
    case sending(progress: Double)
    case failed(ShareFailure, sentCount: Int)
    case mayHaveBeenSent(sentCount: Int)
    case sent
}

@MainActor
final class ShareSending: ObservableObject {
    private static let uploadShare = 0.9

    @Published private(set) var phase: SharePhase = .composing

    private let api: ShareAPI
    private var uploadedPaths: [URL: String] = [:]
    private var everSent: Set<String> = []

    init(api: ShareAPI) {
        self.api = api
    }

    var isSending: Bool {
        if case .sending = phase { return true }
        return false
    }

    func send(_ items: [ShareItem], message: String, to recipients: [ShareRecipient]) async -> [ShareRecipient] {
        guard !isSending, phase != .sent else { return [] }
        phase = .sending(progress: 0)
        guard let paths = await uploaded(items) else { return [] }
        var round = ShareDeliveryRound(checked: recipients.map(\.id), alreadySent: everSent)
        while let identifier = round.next {
            let recipient = recipients.first { $0.id == identifier }
            round.record(await deliver(to: recipient, message: message, attachments: paths), for: identifier)
            phase = .sending(progress: Self.progress(after: round))
        }
        everSent.formUnion(round.sent)
        phase = Self.phase(concluding: round.conclusion)
        let sent = Set(round.sent)
        return recipients.filter { sent.contains($0.id) }
    }

    private func deliver(to recipient: ShareRecipient?, message: String, attachments: [String]) async -> ShareSendOutcome {
        guard let recipient,
              let input = ShareMessageInput.addressed(to: recipient, message: message, attachments: attachments)
        else {
            return .notSent(.refused(detail: ""))
        }
        return await api.send(input)
    }

    private static func progress(after round: ShareDeliveryRound) -> Double {
        let delivered = Double(round.finishedCount) / Double(max(round.order.count, 1))
        return uploadShare + (1 - uploadShare) * delivered
    }

    private static func phase(concluding conclusion: ShareDeliveryConclusion?) -> SharePhase {
        switch conclusion {
        case .allSent: return .sent
        case let .failed(failure, sentCount): return .failed(failure, sentCount: sentCount)
        case let .mayHaveBeenSent(sentCount): return .mayHaveBeenSent(sentCount: sentCount)
        case nil: return .failed(.refused(detail: ""), sentCount: 0)
        }
    }

    private func uploaded(_ items: [ShareItem]) async -> [String]? {
        let totalBytes = max(1, items.reduce(0) { $0 + $1.sizeBytes })
        var paths: [String] = []
        var bytesDone = 0
        for item in items {
            if let held = uploadedPaths[item.fileURL] {
                paths.append(held)
                bytesDone += item.sizeBytes
                continue
            }
            guard let path = await upload(item, bytesBefore: bytesDone, totalBytes: totalBytes) else { return nil }
            uploadedPaths[item.fileURL] = path
            paths.append(path)
            bytesDone += item.sizeBytes
        }
        return paths
    }

    private func upload(_ item: ShareItem, bytesBefore: Int, totalBytes: Int) async -> String? {
        do {
            return try await api.upload(item) { fraction in
                let done = (Double(bytesBefore) + fraction * Double(item.sizeBytes)) / Double(totalBytes)
                Task { @MainActor in
                    guard self.isSending else { return }
                    self.phase = .sending(progress: done * Self.uploadShare)
                }
            }
        } catch let refusal as ShareUploadRefusal {
            phase = .failed(refusal.failure, sentCount: 0)
        } catch is URLError {
            phase = .failed(.unreachable, sentCount: 0)
        } catch {
            phase = .failed(.refused(detail: error.localizedDescription), sentCount: 0)
        }
        return nil
    }
}
