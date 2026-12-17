import SwiftUI

struct ShareComposeView: View {
    @ObservedObject var flow: ShareFlow
    @ObservedObject var destinations: ShareDestinations
    @ObservedObject var sending: ShareSending
    let recipient: ShareRecipient

    @FocusState private var writing: Bool

    var body: some View {
        ZStack(alignment: .bottom) {
            ShareOutsideTap(action: leave)
            sheet.closesKeyboard(isTyping: writing, close: { writing = false })
        }
        .hidesKeyboardSuggestions()
        .accessibilityAction(.escape, leave)
        .onAppear { destinations.askPicture(of: recipient) }
    }

    private var sheet: some View {
        ShareSheet {
            VStack(spacing: 12) {
                heading
                ShareMessageField(message: $flow.message, writing: $writing, isSending: sending.isSending)
                ShareSendStatus(phase: sending.phase)
                ShareFilledButton(
                    title: ShareSendTitle.of(sending.phase, recipientCount: nil),
                    isBusy: sending.isSending || !flow.itemsReady,
                    isEnabled: flow.itemsReady && !sending.isSending,
                    action: { flow.send(to: [recipient]) }
                )
            }
            .padding(EdgeInsets(top: 20, leading: 16, bottom: 12, trailing: 16))
        }
    }

    private func leave() {
        guard !sending.isSending else { return }
        guard !writing else {
            writing = false
            return
        }
        flow.cancel()
    }

    private var heading: some View {
        HStack(spacing: 10) {
            ShareAvatarView(recipient: recipient, picture: destinations.picture(of: recipient), side: 36)
            Text(verbatim: recipient.name)
                .font(.title3.weight(.bold))
                .foregroundColor(ShareLookColor.text)
                .lineLimit(2)
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}
