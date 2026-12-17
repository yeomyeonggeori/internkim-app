import Foundation

enum ShareSendOutcome: Equatable {
    case sent
    case notSent(ShareFailure)
    case mayHaveBeenSent
}

enum ShareFailure: Equatable {
    case unreachable
    case signedOut
    case tooLarge
    case refused(detail: String)
}

enum ShareAnswerReading {
    private struct Answer: Decodable {
        let outcome: String?
        let message: String?
        let error: String?
        let errorCode: String?
    }

    private static let succeeded = "succeeded"
    private static let gatewayTimeout = 504

    private static let failuresBeforeTheRequestLeft: Set<URLError.Code> = [
        .badURL,
        .unsupportedURL,
        .cannotFindHost,
        .cannotConnectToHost,
        .dnsLookupFailed,
        .notConnectedToInternet,
        .internationalRoamingOff,
        .dataNotAllowed,
        .secureConnectionFailed,
        .serverCertificateUntrusted,
        .serverCertificateHasBadDate,
        .serverCertificateNotYetValid,
        .serverCertificateHasUnknownRoot,
        .appTransportSecurityRequiresSecureConnection,
    ]

    static func sendOutcome(status: Int, body: Data) -> ShareSendOutcome {
        let answer = try? JSONDecoder().decode(Answer.self, from: body)
        if (200..<300).contains(status), answer?.outcome == succeeded {
            return .sent
        }
        guard status != gatewayTimeout else { return .mayHaveBeenSent }
        guard let answer, answer.outcome != nil || answer.errorCode != nil || answer.error != nil else {
            return status >= 500 || (200..<300).contains(status) ? .mayHaveBeenSent : .notSent(failure(status: status, detail: ""))
        }
        return .notSent(failure(status: status, detail: detail(of: answer)))
    }

    static func sendOutcome(transportFailure: URLError) -> ShareSendOutcome {
        failuresBeforeTheRequestLeft.contains(transportFailure.code) ? .notSent(.unreachable) : .mayHaveBeenSent
    }

    static func uploadFailure(status: Int, body: Data) -> ShareFailure {
        let answer = try? JSONDecoder().decode(Answer.self, from: body)
        return failure(status: status, detail: answer.map(detail(of:)) ?? "")
    }

    static func uploadedPath(status: Int, body: Data) -> String? {
        struct Uploaded: Decodable {
            struct File: Decodable { let path: String }
            let file: File
        }
        guard (200..<300).contains(status) else { return nil }
        return (try? JSONDecoder().decode(Uploaded.self, from: body))?.file.path
    }

    private static func failure(status: Int, detail: String) -> ShareFailure {
        switch status {
        case 401: return .signedOut
        case 413: return .tooLarge
        default: return .refused(detail: detail)
        }
    }

    private static func detail(of answer: Answer) -> String {
        [answer.message, answer.error, answer.errorCode]
            .compactMap { $0?.trimmingCharacters(in: .whitespacesAndNewlines) }
            .first { !$0.isEmpty } ?? ""
    }
}
