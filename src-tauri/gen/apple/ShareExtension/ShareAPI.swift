import Foundation
import os

struct ShareAPI {
    private static let listLimit = 100
    private static let readTimeout: TimeInterval = 20
    private static let uploadTimeout: TimeInterval = 180
    private static let sendTimeout: TimeInterval = 30
    private static let log = Logger(subsystem: "ai.intern.kim.ShareExtension", category: "api")
    private static let unreserved = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")

    let credential: AttendanceWidgetCredential

    func conversations() async throws -> [ShareListedConversation] {
        struct Listed: Decodable {
            struct Result: Decodable { let conversations: [ShareListedConversation] }
            let outcome: String
            let result: Result?
        }
        let body = try JSONSerialization.data(withJSONObject: ["input": ["limit": Self.listLimit]])
        let request = try toolRequest("conversation_list", body: body, timeout: Self.readTimeout)
        let (data, response) = try await URLSession.shared.data(for: request)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status),
              let listed = try? JSONDecoder().decode(Listed.self, from: data),
              listed.outcome == "succeeded",
              let result = listed.result else {
            Self.log.error("conversation_list was refused: status \(status, privacy: .public) body \(String(decoding: data, as: UTF8.self), privacy: .private)")
            throw ShareAPIRefusal(status: status)
        }
        return result.conversations
    }

    func picture(personID: String) async throws -> Data? {
        let escaped = personID.addingPercentEncoding(withAllowedCharacters: Self.unreserved) ?? personID
        var request = URLRequest(url: try address("/api/v1/people/\(escaped)/picture"), timeoutInterval: Self.readTimeout)
        authorize(&request)
        let (data, response) = try await URLSession.shared.data(for: request)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        return status == 200 && !data.isEmpty ? data : nil
    }

    func upload(_ item: ShareItem, progress: @escaping (Double) -> Void) async throws -> String {
        let filename = item.filename.addingPercentEncoding(withAllowedCharacters: Self.unreserved) ?? "file"
        var request = URLRequest(url: try address("/api/v1/files?filename=\(filename)"), timeoutInterval: Self.uploadTimeout)
        request.httpMethod = "POST"
        request.setValue(item.contentType, forHTTPHeaderField: "Content-Type")
        authorize(&request)
        let (data, response) = try await URLSession.shared.upload(for: request, fromFile: item.fileURL, delegate: ShareUploadProgress(report: progress))
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard let path = ShareAnswerReading.uploadedPath(status: status, body: data) else {
            Self.log.error("an upload was refused: status \(status, privacy: .public) body \(String(decoding: data, as: UTF8.self), privacy: .private)")
            throw ShareUploadRefusal(failure: ShareAnswerReading.uploadFailure(status: status, body: data))
        }
        return path
    }

    func send(_ input: ShareMessageInput) async -> ShareSendOutcome {
        do {
            let request = try toolRequest("message_send", body: try JSONEncoder().encode(["input": input]), timeout: Self.sendTimeout)
            let (data, response) = try await URLSession.shared.data(for: request)
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            let outcome = ShareAnswerReading.sendOutcome(status: status, body: data)
            if outcome != .sent {
                Self.log.error("message_send did not succeed: status \(status, privacy: .public) body \(String(decoding: data, as: UTF8.self), privacy: .private)")
            }
            return outcome
        } catch let failure as URLError {
            Self.log.error("message_send got no answer: \(failure.localizedDescription, privacy: .public)")
            return ShareAnswerReading.sendOutcome(transportFailure: failure)
        } catch {
            Self.log.error("message_send could not be asked: \(error.localizedDescription, privacy: .public)")
            return .notSent(.refused(detail: error.localizedDescription))
        }
    }

    private func toolRequest(_ tool: String, body: Data, timeout: TimeInterval) throws -> URLRequest {
        var request = URLRequest(url: try address("/api/v1/tools/\(tool)/invoke"), timeoutInterval: timeout)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = body
        authorize(&request)
        return request
    }

    private func address(_ path: String) throws -> URL {
        guard let url = URL(string: credential.origin + path) else { throw URLError(.badURL) }
        return url
    }

    private func authorize(_ request: inout URLRequest) {
        request.setValue("Bearer \(credential.token)", forHTTPHeaderField: "Authorization")
    }
}

struct ShareAPIRefusal: Error {
    let status: Int
}

struct ShareUploadRefusal: Error {
    let failure: ShareFailure
}

private final class ShareUploadProgress: NSObject, URLSessionTaskDelegate {
    private let report: (Double) -> Void

    init(report: @escaping (Double) -> Void) {
        self.report = report
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didSendBodyData bytesSent: Int64, totalBytesSent: Int64, totalBytesExpectedToSend: Int64) {
        guard totalBytesExpectedToSend > 0 else { return }
        report(Double(totalBytesSent) / Double(totalBytesExpectedToSend))
    }
}
