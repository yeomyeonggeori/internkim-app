import UniformTypeIdentifiers

enum ShareItemKind: Equatable {
    case file(UTType)
    case accompanyingText
    case unsupported

    static func of(registered identifiers: [String], isNamed: Bool) -> ShareItemKind {
        let registered = identifiers.compactMap { UTType($0) }
        if let movie = registered.first(where: { $0.conforms(to: .movie) }) { return .file(movie) }
        if let image = registered.first(where: { $0 == .jpeg }) ?? registered.first(where: { $0.conforms(to: .image) }) {
            return .file(image)
        }
        let contents = registered.filter { $0.conforms(to: .data) && !$0.conforms(to: .url) }
        if let document = contents.first(where: { !$0.conforms(to: .text) }) { return .file(document) }
        let isFileAddress = registered.contains { $0.conforms(to: .fileURL) }
        let isWebAddress = !isFileAddress && registered.contains { $0.conforms(to: .url) }
        guard !isWebAddress else { return .accompanyingText }
        guard let text = contents.first else { return .unsupported }
        return isNamed || isFileAddress ? .file(text) : .accompanyingText
    }
}
