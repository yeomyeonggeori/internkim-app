import SwiftUI

struct SharePickerFooter: View {
    @ObservedObject var flow: ShareFlow
    @ObservedObject var sending: ShareSending
    let writing: FocusState<Bool>.Binding

    var body: some View {
        VStack(spacing: 12) {
            ShareMessageField(message: $flow.message, writing: writing, isSending: sending.isSending)
            ShareSendStatus(phase: sending.phase)
            ShareFilledButton(
                title: ShareSendTitle.of(sending.phase, recipientCount: flow.selection.count),
                isBusy: sending.isSending || !flow.itemsReady,
                isEnabled: flow.itemsReady && !sending.isSending,
                action: flow.sendToSelection
            )
        }
        .padding(EdgeInsets(top: 12, leading: 16, bottom: 12, trailing: 16))
        .overlay(Rectangle().fill(ShareLookColor.border).frame(height: 1), alignment: .top)
    }
}
