import Intents
import os

enum ShareDonation {
    private static let log = Logger(subsystem: "ai.intern.kim.ShareExtension", category: "donation")

    static func donateSent(to recipient: ShareRecipient, picture: Data?) {
        guard let conversationID = recipient.conversationID else { return }
        let image = picture.map { INImage(imageData: $0) }
        let intent = intent(to: recipient, conversationID: conversationID, image: image)
        let interaction = INInteraction(intent: intent, response: nil)
        interaction.direction = .outgoing
        interaction.donate { error in
            guard let error else { return }
            log.error("the sent conversation was not offered to the share sheet: \(error.localizedDescription, privacy: .public)")
        }
    }

    static func intent(to recipient: ShareRecipient, conversationID: String, image: INImage?) -> INSendMessageIntent {
        guard recipient.kind == .channel else {
            let person = INPerson(
                personHandle: INPersonHandle(value: recipient.personID ?? conversationID, type: .unknown),
                nameComponents: nil,
                displayName: recipient.name,
                image: image,
                contactIdentifier: nil,
                customIdentifier: recipient.personID ?? conversationID
            )
            return INSendMessageIntent(
                recipients: [person],
                outgoingMessageType: .outgoingMessageText,
                content: nil,
                speakableGroupName: nil,
                conversationIdentifier: conversationID,
                serviceName: nil,
                sender: nil,
                attachments: nil
            )
        }
        let intent = INSendMessageIntent(
            recipients: nil,
            outgoingMessageType: .outgoingMessageText,
            content: nil,
            speakableGroupName: INSpeakableString(spokenPhrase: recipient.name),
            conversationIdentifier: conversationID,
            serviceName: nil,
            sender: nil,
            attachments: nil
        )
        intent.setImage(image, forParameterNamed: \.speakableGroupName)
        return intent
    }
}
