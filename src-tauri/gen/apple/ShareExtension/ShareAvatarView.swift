import SwiftUI

struct ShareAvatarView: View {
    let recipient: ShareRecipient
    let picture: UIImage?
    let side: CGFloat

    var body: some View {
        Group {
            if let picture {
                Image(uiImage: picture)
                    .resizable()
                    .scaledToFill()
            } else {
                Text(verbatim: ShareAvatarArt.mark(for: recipient))
                    .font(.system(size: side * 0.4, weight: .bold))
                    .foregroundColor(ShareLookColor.avatarMark)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(recipient.kind == .channel ? ShareLookColor.field : ShareLookColor.avatarFill)
            }
        }
        .frame(width: side, height: side)
        .clipShape(RoundedRectangle(cornerRadius: recipient.kind == .channel ? side / 4 : side / 2, style: .continuous))
        .accessibilityHidden(true)
    }
}
