import SwiftUI

struct SharePickerRow: View {
    let recipient: ShareRecipient
    let picture: UIImage?
    let isChecked: Bool
    let isEnabled: Bool
    let toggle: () -> Void

    @ScaledMetric private var markSide: CGFloat = 24

    var body: some View {
        Button(action: toggle) {
            HStack(spacing: 12) {
                ShareAvatarView(recipient: recipient, picture: picture, side: 40)
                names
                Spacer(minLength: 0)
                mark
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 10)
            .frame(minHeight: 60)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isChecked ? .isSelected : [])
    }

    private var names: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: recipient.name)
                .font(.body)
                .foregroundColor(ShareLookColor.text)
            if let subtitle = ShareWords.subtitle(of: recipient, now: Date()) {
                subtitle
                    .font(.caption)
                    .foregroundColor(ShareLookColor.secondary)
            }
        }
    }

    @ViewBuilder
    private var mark: some View {
        if isChecked {
            ZStack {
                Circle().fill(ShareLookColor.button)
                Image(systemName: "checkmark")
                    .font(.system(size: markSide * 0.5, weight: .bold))
                    .foregroundColor(ShareLookColor.buttonText)
            }
            .frame(width: markSide, height: markSide)
            .accessibilityHidden(true)
        } else {
            Circle()
                .strokeBorder(ShareLookColor.secondary, lineWidth: 1.5)
                .frame(width: markSide, height: markSide)
                .accessibilityHidden(true)
        }
    }
}
