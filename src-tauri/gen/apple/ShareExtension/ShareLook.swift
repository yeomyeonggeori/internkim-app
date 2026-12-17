import SwiftUI
import UIKit

enum ShareLook {
    static let text = dynamic(light: 0x09090B, dark: 0xFAFAFA)
    static let secondary = dynamic(light: 0x71717A, dark: 0xA1A1AA)
    static let border = dynamic(light: 0xE4E4E7, dark: 0x27272A)
    static let sheet = dynamic(light: 0xFFFFFF, dark: 0x09090B)
    static let field = dynamic(light: 0xF4F4F5, dark: 0x18181B)
    static let button = dynamic(light: 0x18181B, dark: 0xFAFAFA)
    static let buttonText = dynamic(light: 0xFAFAFA, dark: 0x18181B)
    static let avatarFill = dynamic(light: 0xE4E4E7, dark: 0x27272A)
    static let avatarMark = dynamic(light: 0x3F3F46, dark: 0xD4D4D8)
    static let failure = dynamic(light: 0xB91C1C, dark: 0xF87171)

    static let smallestTarget: CGFloat = 44
    static let sheetCorner: CGFloat = 22

    private static func dynamic(light: UInt32, dark: UInt32) -> UIColor {
        UIColor { traits in
            color(traits.userInterfaceStyle == .dark ? dark : light)
        }
    }

    private static func color(_ hex: UInt32) -> UIColor {
        UIColor(
            red: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1
        )
    }
}

enum ShareLookColor {
    static let text = Color(ShareLook.text)
    static let secondary = Color(ShareLook.secondary)
    static let border = Color(ShareLook.border)
    static let sheet = Color(ShareLook.sheet)
    static let field = Color(ShareLook.field)
    static let button = Color(ShareLook.button)
    static let buttonText = Color(ShareLook.buttonText)
    static let avatarFill = Color(ShareLook.avatarFill)
    static let avatarMark = Color(ShareLook.avatarMark)
    static let failure = Color(ShareLook.failure)
    static let touchable = Color.black.opacity(0.02)
}
