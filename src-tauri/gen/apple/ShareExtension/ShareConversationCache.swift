import CryptoKit
import Foundation
import os

struct ShareConversationCache {
    private static let conversationsFile = "conversations.json"
    private static let picturesFolder = "pictures"
    private static let log = Logger(subsystem: "ai.intern.kim.ShareExtension", category: "cache")

    let root: URL
    let accountFolder: URL

    init(root: URL, origin: String, token: String) {
        self.root = root
        accountFolder = root.appendingPathComponent(Self.digest(of: "\(origin)\n\(token)"), isDirectory: true)
    }

    static func sharedRoot() -> URL? {
        FileManager.default
            .containerURL(forSecurityApplicationGroupIdentifier: AttendanceWidgetStore.appGroup)?
            .appendingPathComponent("Library/Caches/ShareExtension", isDirectory: true)
    }

    static func forgetEveryAccount(in root: URL) {
        guard FileManager.default.fileExists(atPath: root.path) else { return }
        remove(root)
    }

    func conversations() -> [ShareListedConversation]? {
        guard let data = try? Data(contentsOf: accountFolder.appendingPathComponent(Self.conversationsFile)) else { return nil }
        return try? JSONDecoder().decode([ShareListedConversation].self, from: data)
    }

    func keep(_ conversations: [ShareListedConversation]) {
        guard let data = try? JSONEncoder().encode(conversations) else { return }
        write(data, to: accountFolder.appendingPathComponent(Self.conversationsFile))
    }

    func picture(personID: String) -> Data? {
        try? Data(contentsOf: pictureFile(personID: personID))
    }

    func keepPicture(_ data: Data, personID: String) {
        write(data, to: pictureFile(personID: personID))
    }

    func forgetOtherAccounts() {
        let folders = (try? FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)) ?? []
        for folder in folders where folder.lastPathComponent != accountFolder.lastPathComponent {
            Self.remove(folder)
        }
    }

    private func pictureFile(personID: String) -> URL {
        accountFolder
            .appendingPathComponent(Self.picturesFolder, isDirectory: true)
            .appendingPathComponent(Self.digest(of: personID))
    }

    private func write(_ data: Data, to file: URL) {
        do {
            try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try data.write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        } catch {
            Self.log.error("the share cache could not be written: \(error.localizedDescription, privacy: .public)")
        }
    }

    private static func remove(_ place: URL) {
        do {
            try FileManager.default.removeItem(at: place)
        } catch {
            log.error("the share cache could not be removed: \(error.localizedDescription, privacy: .public)")
        }
    }

    private static func digest(of text: String) -> String {
        SHA256.hash(data: Data(text.utf8)).map { String(format: "%02x", $0) }.joined()
    }
}
