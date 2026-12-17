import SwiftUI
import UIKit

private struct ShareKeyboardDismissal: ViewModifier {
    let isTyping: Bool
    let close: () -> Void

    private static let pull: CGFloat = 20

    func body(content: Content) -> some View {
        content
            .contentShape(Rectangle())
            .onTapGesture {
                if isTyping { close() }
            }
            .simultaneousGesture(
                DragGesture(minimumDistance: Self.pull).onChanged { value in
                    if value.translation.height > Self.pull { close() }
                },
                including: isTyping ? .all : .subviews
            )
    }
}

private struct ShareKeyboardWithoutSuggestions: ViewModifier {
    func body(content: Content) -> some View {
        content.onReceive(
            NotificationCenter.default.publisher(for: UITextField.textDidBeginEditingNotification)
        ) { notification in
            guard let field = notification.object as? UITextField else { return }
            field.spellCheckingType = .no
            field.reloadInputViews()
        }
    }
}

extension View {
    func closesKeyboard(isTyping: Bool, close: @escaping () -> Void) -> some View {
        modifier(ShareKeyboardDismissal(isTyping: isTyping, close: close))
    }

    func hidesKeyboardSuggestions() -> some View {
        modifier(ShareKeyboardWithoutSuggestions())
    }
}
