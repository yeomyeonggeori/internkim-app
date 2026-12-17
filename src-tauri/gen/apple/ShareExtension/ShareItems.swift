import Foundation
import UniformTypeIdentifiers

struct ShareItem: Equatable {
    let fileURL: URL
    let filename: String
    let contentType: String
    let sizeBytes: Int
}

enum ShareItemLimits {
    static let largestCount = 5
    static let largestFileBytes = 25 * 1024 * 1024
}

enum ShareItemProblem: Equatable {
    case tooMany(count: Int)
    case tooLarge(filename: String)
    case unreadable

    static func of(count: Int) -> ShareItemProblem? {
        count > ShareItemLimits.largestCount ? .tooMany(count: count) : nil
    }

    static func of(_ items: [ShareItem]) -> ShareItemProblem? {
        if let oversized = items.first(where: { $0.sizeBytes > ShareItemLimits.largestFileBytes }) {
            return .tooLarge(filename: oversized.filename)
        }
        return items.isEmpty ? .unreadable : nil
    }
}

final class ShareItemLoader {
    let folder: URL

    init() {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("share-\(UUID().uuidString)", isDirectory: true)
    }

    static func providers(in context: NSExtensionContext?) -> [NSItemProvider] {
        let items = context?.inputItems.compactMap { $0 as? NSExtensionItem } ?? []
        return items.flatMap { $0.attachments ?? [] }
    }

    func load(_ providers: [NSItemProvider]) async throws -> [ShareItem] {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var loaded: [ShareItem] = []
        for (index, provider) in providers.enumerated() {
            guard let item = try await load(provider, index: index) else { continue }
            loaded.append(item)
        }
        return loaded
    }

    func removeCopies() {
        try? FileManager.default.removeItem(at: folder)
    }

    private func load(_ provider: NSItemProvider, index: Int) async throws -> ShareItem? {
        let type: UTType
        switch ShareItemKind.of(registered: provider.registeredTypeIdentifiers, isNamed: provider.suggestedName != nil) {
        case let .file(chosen): type = chosen
        case .accompanyingText: return nil
        case .unsupported: throw CocoaError(.fileReadUnknown)
        }
        let copied = try await copiedFile(of: provider, type: type, index: index)
        let size = (try? copied.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        let fileType = UTType(filenameExtension: copied.pathExtension) ?? type
        return ShareItem(
            fileURL: copied,
            filename: copied.lastPathComponent,
            contentType: fileType.preferredMIMEType ?? type.preferredMIMEType ?? "application/octet-stream",
            sizeBytes: size
        )
    }

    private func copiedFile(of provider: NSItemProvider, type: UTType, index: Int) async throws -> URL {
        let place = folder.appendingPathComponent(String(index), isDirectory: true)
        try FileManager.default.createDirectory(at: place, withIntermediateDirectories: true)
        let suggested = provider.suggestedName
        return try await withCheckedThrowingContinuation { continuation in
            _ = provider.loadFileRepresentation(forTypeIdentifier: type.identifier) { url, error in
                guard let url else {
                    continuation.resume(throwing: error ?? CocoaError(.fileReadUnknown))
                    return
                }
                let name = Self.filename(of: url, suggested: suggested, type: type)
                let destination = place.appendingPathComponent(name)
                do {
                    try FileManager.default.copyItem(at: url, to: destination)
                    continuation.resume(returning: destination)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private static func filename(of url: URL, suggested offered: String?, type: UTType) -> String {
        let suggested = offered?.replacingOccurrences(of: "/", with: "-").trimmingCharacters(in: .whitespacesAndNewlines)
        guard let suggested, !suggested.isEmpty, suggested != "." , suggested != ".." else { return url.lastPathComponent }
        guard URL(fileURLWithPath: suggested).pathExtension.isEmpty else { return suggested }
        let fileExtension = url.pathExtension.isEmpty ? (type.preferredFilenameExtension ?? "") : url.pathExtension
        return fileExtension.isEmpty ? suggested : "\(suggested).\(fileExtension)"
    }
}
