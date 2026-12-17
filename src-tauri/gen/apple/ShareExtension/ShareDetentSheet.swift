import SwiftUI

struct ShareDetentSheet<Chrome: View, List: View, Footer: View>: View {
    @Binding var detent: ShareSheetDetent
    let isLocked: Bool
    let dismiss: () -> Void
    @ViewBuilder let chrome: Chrome
    @ViewBuilder let list: List
    @ViewBuilder let footer: Footer

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ScaledMetric private var row: CGFloat = 60
    @ScaledMetric(relativeTo: .caption) private var sectionTitle: CGFloat = 26
    @State private var chromeHeight: CGFloat = 0
    @State private var listHeight: CGFloat = 0
    @GestureState private var dragged: CGFloat = 0

    var body: some View {
        GeometryReader { proxy in
            let heights = ShareSheetHeights.measure(
                available: proxy.size.height,
                chrome: chromeHeight,
                list: listHeight,
                row: row,
                sectionTitle: sectionTitle
            )
            VStack(spacing: 0) {
                Spacer(minLength: 0)
                ShareSheet {
                    handle
                    ScrollView {
                        list.background(measured(ListHeightKey.self))
                    }
                    .highPriorityGesture(drag, including: listMovesSheet(in: heights) ? .all : .subviews)
                    footer
                }
                .frame(height: shown(in: heights), alignment: .top)
            }
        }
        .onPreferenceChange(ChromeHeightKey.self) { chromeHeight = $0 }
        .onPreferenceChange(ListHeightKey.self) { listHeight = $0 }
        .transition(.move(edge: .bottom))
    }

    private var handle: some View {
        VStack(spacing: 0) {
            grabber
            chrome
        }
        .background(measured(ChromeHeightKey.self))
        .contentShape(Rectangle())
        .gesture(drag, including: isLocked ? .subviews : .all)
    }

    private var grabber: some View {
        Button(action: toggle) {
            Capsule()
                .fill(ShareLookColor.border)
                .frame(width: 36, height: 5)
                .frame(maxWidth: .infinity, minHeight: 18)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(detent == .resting ? Text("Expand the list") : Text("Collapse the list"))
    }

    private var drag: some Gesture {
        DragGesture(minimumDistance: 8, coordinateSpace: .global)
            .updating($dragged) { value, state, _ in
                state = value.translation.height
            }
            .onEnded { value in
                switch ShareSheetDrag.outcome(
                    from: detent,
                    moved: value.translation.height,
                    predicted: value.predictedEndTranslation.height
                ) {
                case .stay:
                    settle(to: detent)
                case let .move(next):
                    settle(to: next)
                case .dismiss:
                    dismiss()
                }
            }
    }

    private func listMovesSheet(in heights: ShareSheetHeights) -> Bool {
        !isLocked && detent == .resting && heights.resting < heights.expanded
    }

    private func shown(in heights: ShareSheetHeights) -> CGFloat {
        min(max(heights.height(of: detent) - dragged, 0), heights.expanded)
    }

    private func toggle() {
        settle(to: detent == .resting ? .expanded : .resting)
    }

    private func settle(to next: ShareSheetDetent) {
        withAnimation(reduceMotion ? nil : .spring(response: 0.32, dampingFraction: 0.86)) {
            detent = next
        }
    }

    private func measured<Key: PreferenceKey>(_ key: Key.Type) -> some View where Key.Value == CGFloat {
        GeometryReader { proxy in
            Color.clear.preference(key: key, value: proxy.size.height)
        }
    }
}

private struct ChromeHeightKey: PreferenceKey {
    static let defaultValue: CGFloat = 0

    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}

private struct ListHeightKey: PreferenceKey {
    static let defaultValue: CGFloat = 0

    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}
