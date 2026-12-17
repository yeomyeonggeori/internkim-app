import SwiftUI

struct ShareOutsideTap: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            ShareLookColor.touchable
        }
        .buttonStyle(.plain)
        .ignoresSafeArea()
        .accessibilityLabel(Text("Cancel"))
    }
}
