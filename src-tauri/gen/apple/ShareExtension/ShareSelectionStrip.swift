import SwiftUI

struct ShareSelectionStrip: View {
    let recipients: [ShareRecipient]
    let picture: (ShareRecipient) -> UIImage?
    let isEnabled: Bool
    let remove: (ShareRecipient) -> Void

    @ScaledMetric(relativeTo: .caption) private var nameWidth: CGFloat = 60

    var body: some View {
        ScrollViewReader { scroller in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 8) {
                    ForEach(recipients) { recipient in
                        chip(recipient).id(recipient.id)
                    }
                }
                .padding(.horizontal, 12)
            }
            .onChange(of: recipients.last?.id) { newest in
                withAnimation { scroller.scrollTo(newest, anchor: .trailing) }
            }
        }
        .padding(.bottom, 8)
        .overlay(Rectangle().fill(ShareLookColor.border).frame(height: 1), alignment: .bottom)
    }

    private func chip(_ recipient: ShareRecipient) -> some View {
        Button {
            remove(recipient)
        } label: {
            VStack(spacing: 4) {
                ShareAvatarView(recipient: recipient, picture: picture(recipient), side: 44)
                    .overlay(removeMark.offset(x: 6, y: -4), alignment: .topTrailing)
                Text(verbatim: recipient.name)
                    .font(.caption)
                    .foregroundColor(ShareLookColor.text)
                    .lineLimit(1)
            }
            .frame(width: nameWidth)
            .padding(.top, 4)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .accessibilityElement(children: .ignore)
        .accessibilityAddTraits(.isButton)
        .accessibilityLabel(Text("Remove \(recipient.name)"))
    }

    private var removeMark: some View {
        Image(systemName: "xmark")
            .font(.system(size: 9, weight: .bold))
            .foregroundColor(ShareLookColor.buttonText)
            .frame(width: 18, height: 18)
            .background(Circle().fill(ShareLookColor.button))
            .overlay(Circle().stroke(ShareLookColor.sheet, lineWidth: 1.5))
    }
}
