import UIKit
import os

@MainActor
final class ShareDestinations: ObservableObject {
    private static let pictureSide: CGFloat = 120
    private static let log = Logger(subsystem: "ai.intern.kim.ShareExtension", category: "destinations")

    @Published private(set) var list: ShareDestinationList
    @Published private(set) var hasListed: Bool
    @Published private(set) var refreshFailed = false
    @Published private(set) var pictures: [String: UIImage] = [:]

    private let api: ShareAPI
    private let cache: ShareConversationCache?
    private var picturesAsked: Set<String> = []

    init(api: ShareAPI, cache: ShareConversationCache?) {
        self.api = api
        self.cache = cache
        let held = cache?.conversations()
        list = ShareDestinationList(listed: held ?? [])
        hasListed = held != nil
    }

    func refresh() async {
        do {
            let listed = try await api.conversations()
            cache?.keep(listed)
            list = ShareDestinationList(listed: listed)
            hasListed = true
            refreshFailed = false
        } catch {
            Self.log.error("the conversations could not be refreshed: \(error.localizedDescription, privacy: .public)")
            refreshFailed = true
        }
    }

    func picture(of recipient: ShareRecipient) -> UIImage? {
        switch recipient.kind {
        case .agent: return ShareAgentArt.image
        case .channel: return nil
        case .person: return recipient.personID.flatMap { pictures[$0] }
        }
    }

    func pictureData(of recipient: ShareRecipient) -> Data? {
        switch recipient.kind {
        case .agent: return ShareAgentArt.image?.pngData()
        case .channel: return ShareAvatarArt.pngData(for: recipient)
        case .person:
            guard let personID = recipient.personID, let held = cache?.picture(personID: personID) else {
                return ShareAvatarArt.pngData(for: recipient)
            }
            return held
        }
    }

    func askPicture(of recipient: ShareRecipient) {
        guard recipient.kind == .person, let personID = recipient.personID, !picturesAsked.contains(personID) else { return }
        picturesAsked.insert(personID)
        if let held = cache?.picture(personID: personID), let image = UIImage(data: held) {
            pictures[personID] = image
        }
        Task { await fetchPicture(personID: personID) }
    }

    private func fetchPicture(personID: String) async {
        do {
            guard let fetched = try await api.picture(personID: personID),
                  let small = ShareDownsampling.downsampled(fetched, largestPixels: Self.pictureSide),
                  let data = UIImage(cgImage: small).pngData() else { return }
            cache?.keepPicture(data, personID: personID)
            pictures[personID] = UIImage(data: data)
        } catch {
            Self.log.error("a picture could not be fetched: \(error.localizedDescription, privacy: .public)")
        }
    }
}
