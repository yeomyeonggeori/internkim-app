import SwiftUI

struct ShareMessageField: View {
    @Binding var message: String
    let writing: FocusState<Bool>.Binding
    let isSending: Bool

    var body: some View {
        TextField("Write a message.", text: $message)
            .font(.body)
            .foregroundColor(ShareLookColor.text)
            .disableAutocorrection(true)
            .padding(EdgeInsets(top: 8, leading: 2, bottom: 12, trailing: 2))
            .frame(minHeight: ShareLook.smallestTarget)
            .overlay(Rectangle().fill(ShareLookColor.border).frame(height: 1), alignment: .bottom)
            .focused(writing)
            .disabled(isSending)
            .accessibilityLabel(Text("Message"))
    }
}

struct ShareSendStatus: View {
    let phase: SharePhase

    var body: some View {
        switch phase {
        case let .sending(progress):
            ProgressView(value: progress)
                .tint(ShareLookColor.button)
                .accessibilityLabel(Text("Sending…"))
        case let .failed(failure, sentCount):
            lines {
                sentLine(sentCount)
                ShareWords.failure(failure)
                    .font(.subheadline)
                    .foregroundColor(ShareLookColor.failure)
                if case let .refused(detail) = failure, !detail.isEmpty {
                    Text(verbatim: detail)
                        .font(.caption)
                        .foregroundColor(ShareLookColor.secondary)
                }
            }
        case let .mayHaveBeenSent(sentCount):
            lines {
                sentLine(sentCount)
                Text("No answer came back, so it may have been sent. Check the conversation before sending again.")
                    .font(.subheadline)
                    .foregroundColor(ShareLookColor.failure)
            }
        case .composing, .sent:
            EmptyView()
        }
    }

    private func lines<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 4) { content() }
            .frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private func sentLine(_ sentCount: Int) -> some View {
        if sentCount > 0 {
            Text("Sent to \(sentCount).")
                .font(.subheadline)
                .foregroundColor(ShareLookColor.secondary)
        }
    }
}

enum ShareSendTitle {
    static func of(_ phase: SharePhase, recipientCount: Int?) -> Text {
        switch phase {
        case .sending: return Text("Sending…")
        case .failed: return Text("Send again")
        case .mayHaveBeenSent: return Text("Send again anyway")
        case .composing, .sent: return recipientCount.map { Text("\($0) Send") } ?? Text("Send")
        }
    }
}
