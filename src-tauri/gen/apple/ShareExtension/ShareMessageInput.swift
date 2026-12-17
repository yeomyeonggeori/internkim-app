import Foundation

struct ShareMessageInput: Encodable, Equatable {
    let targetType: String
    let personHint: String?
    let channelID: String?
    let sender: String?
    let message: String
    let attachments: [String]

    static func addressed(to recipient: ShareRecipient, message: String, attachments: [String]) -> ShareMessageInput? {
        let text = message.trimmingCharacters(in: .whitespacesAndNewlines)
        switch recipient.kind {
        case .agent:
            return ShareMessageInput(targetType: "directMessage", personHint: nil, channelID: nil, sender: nil, message: text, attachments: attachments)
        case .person:
            guard let personID = recipient.personID else { return nil }
            return ShareMessageInput(targetType: "directMessage", personHint: personID, channelID: nil, sender: nil, message: text, attachments: attachments)
        case .channel:
            guard let channelID = recipient.conversationID else { return nil }
            return ShareMessageInput(targetType: "channel", personHint: nil, channelID: channelID, sender: "requester", message: text, attachments: attachments)
        }
    }
}
