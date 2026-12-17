import UIKit

enum ShareAgentArt {
    private static let artworkName = "internkim.square"
    private static let largestPixels: CGFloat = 120

    static let image: UIImage? = {
        guard let url = Bundle.main.url(forResource: artworkName, withExtension: "png"),
              let small = ShareDownsampling.downsampled(url, largestPixels: largestPixels) else { return nil }
        return UIImage(cgImage: small)
    }()
}

enum ShareAvatarArt {
    private static let side: CGFloat = 120

    static func initial(of name: String) -> String {
        name.trimmingCharacters(in: .whitespacesAndNewlines).first.map { String($0).uppercased() } ?? "?"
    }

    static func mark(for recipient: ShareRecipient) -> String {
        recipient.kind == .channel ? "#" : initial(of: recipient.name)
    }

    static func pngData(for recipient: ShareRecipient) -> Data? {
        let bounds = CGRect(x: 0, y: 0, width: side, height: side)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let image = UIGraphicsImageRenderer(bounds: bounds, format: format).image { _ in
            let corner = recipient.kind == .channel ? side / 4 : side / 2
            ShareLook.avatarFill.resolvedColor(with: UITraitCollection(userInterfaceStyle: .light)).setFill()
            UIBezierPath(roundedRect: bounds, cornerRadius: corner).fill()
            let attributes: [NSAttributedString.Key: Any] = [
                .font: UIFont.systemFont(ofSize: side * 0.42, weight: .bold),
                .foregroundColor: ShareLook.avatarMark.resolvedColor(with: UITraitCollection(userInterfaceStyle: .light)),
            ]
            let text = NSAttributedString(string: mark(for: recipient), attributes: attributes)
            let size = text.size()
            text.draw(at: CGPoint(x: (side - size.width) / 2, y: (side - size.height) / 2))
        }
        return image.pngData()
    }
}
