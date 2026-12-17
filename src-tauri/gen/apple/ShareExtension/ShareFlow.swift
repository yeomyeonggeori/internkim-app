import Intents
import UIKit
import os

enum ShareScreen: Equatable {
    case starting
    case signedOut
    case notice(ShareItemProblem)
    case picker
    case compose(ShareRecipient)
}

@MainActor
final class ShareFlow: ObservableObject {
    private static let log = Logger(subsystem: "ai.intern.kim.ShareExtension", category: "flow")

    @Published private(set) var screen: ShareScreen = .starting
    @Published private(set) var items: [ShareItem] = []
    @Published private(set) var itemsReady = false
    @Published var message = ""
    @Published private(set) var selection = ShareSelection()

    let destinations: ShareDestinations?
    let sending: ShareSending?

    private weak var context: NSExtensionContext?
    private let loader = ShareItemLoader()
    private let suggestedConversationID: String?

    init(context: NSExtensionContext?, credential: AttendanceWidgetCredential?) {
        self.context = context
        suggestedConversationID = (context?.intent as? INSendMessageIntent)?.conversationIdentifier
        guard let credential else {
            destinations = nil
            sending = nil
            return
        }
        let api = ShareAPI(credential: credential)
        let cache = ShareConversationCache.sharedRoot().map {
            ShareConversationCache(root: $0, origin: credential.origin, token: credential.token)
        }
        cache?.forgetOtherAccounts()
        destinations = ShareDestinations(api: api, cache: cache)
        sending = ShareSending(api: api)
    }

    func start() {
        guard let destinations else {
            ShareConversationCache.sharedRoot().map(ShareConversationCache.forgetEveryAccount)
            screen = .signedOut
            return
        }
        let providers = ShareItemLoader.providers(in: context)
        if let problem = ShareItemProblem.of(count: providers.count) {
            screen = .notice(problem)
            return
        }
        screen = firstScreen(in: destinations.list, final: false)
        Task { await loadItems(providers) }
        Task { await refreshDestinations(destinations) }
    }

    var isSending: Bool {
        sending?.isSending ?? false
    }

    func toggle(_ recipient: ShareRecipient) {
        guard !isSending else { return }
        selection.toggle(recipient)
    }

    func sendToSelection() {
        send(to: selection.recipients)
    }

    func send(to recipients: [ShareRecipient]) {
        guard let sending, itemsReady, !recipients.isEmpty else { return }
        Task {
            let sent = await sending.send(items, message: message, to: recipients)
            sent.forEach(donate)
            guard sending.phase == .sent else {
                selection.remove(sent.map(\.id))
                return
            }
            finish()
        }
    }

    func cancel() {
        guard !isSending else { return }
        loader.removeCopies()
        context?.cancelRequest(withError: CocoaError(.userCancelled))
    }

    private func donate(_ recipient: ShareRecipient) {
        ShareDonation.donateSent(to: recipient, picture: destinations?.pictureData(of: recipient))
    }

    private func finish() {
        loader.removeCopies()
        context?.completeRequest(returningItems: nil)
    }

    private func firstScreen(in list: ShareDestinationList, final: Bool) -> ShareScreen {
        guard let suggestedConversationID else { return .picker }
        if let recipient = list.recipient(conversationID: suggestedConversationID) {
            return .compose(recipient)
        }
        return final ? .picker : .starting
    }

    private func refreshDestinations(_ destinations: ShareDestinations) async {
        await destinations.refresh()
        guard screen == .starting else { return }
        screen = firstScreen(in: destinations.list, final: true)
    }

    private func loadItems(_ providers: [NSItemProvider]) async {
        do {
            let loaded = try await loader.load(providers)
            if let problem = ShareItemProblem.of(loaded) {
                screen = .notice(problem)
                return
            }
            items = loaded
            itemsReady = true
        } catch {
            Self.log.error("the shared items could not be read: \(error.localizedDescription, privacy: .public)")
            screen = .notice(.unreadable)
        }
    }
}
