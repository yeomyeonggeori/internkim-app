import SwiftUI

struct ShareRootView: View {
    @ObservedObject var flow: ShareFlow

    var body: some View {
        ZStack(alignment: .bottom) {
            Color.clear
            screen
        }
        .animation(.easeOut(duration: 0.2), value: flow.screen)
    }

    @ViewBuilder
    private var screen: some View {
        switch flow.screen {
        case .starting:
            ShareSheet {
                ProgressView()
                    .frame(maxWidth: .infinity, minHeight: 120)
                    .accessibilityLabel(Text("Loading"))
            }
        case .signedOut:
            ShareNoticeView(text: Text("Open Intern Kim and sign in to send from here."), close: flow.cancel)
        case let .notice(problem):
            ShareNoticeView(text: ShareWords.problem(problem), close: flow.cancel)
        case .picker:
            if let destinations = flow.destinations, let sending = flow.sending {
                SharePickerView(flow: flow, destinations: destinations, sending: sending)
            }
        case let .compose(recipient):
            if let destinations = flow.destinations, let sending = flow.sending {
                ShareComposeView(flow: flow, destinations: destinations, sending: sending, recipient: recipient)
            }
        }
    }
}

struct ShareSheet<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(spacing: 0) { content }
            .frame(maxWidth: .infinity)
            .background(
                ShareLookColor.sheet
                    .clipShape(TopRoundedShape(radius: ShareLook.sheetCorner))
                    .ignoresSafeArea(edges: .bottom)
            )
            .transition(.move(edge: .bottom))
    }
}

struct ShareNoticeView: View {
    let text: Text
    let close: () -> Void

    var body: some View {
        ShareSheet {
            VStack(spacing: 16) {
                text
                    .font(.body)
                    .foregroundColor(ShareLookColor.text)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                ShareFilledButton(title: Text("Close"), action: close)
            }
            .padding(EdgeInsets(top: 28, leading: 16, bottom: 20, trailing: 16))
        }
    }
}

struct ShareFilledButton: View {
    let title: Text
    var isBusy = false
    var isEnabled = true
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                if isBusy {
                    ProgressView().tint(ShareLookColor.buttonText)
                }
                title.font(.headline)
            }
            .foregroundColor(ShareLookColor.buttonText)
            .frame(maxWidth: .infinity, minHeight: 52)
            .background(ShareLookColor.button.opacity(isEnabled ? 1 : 0.4))
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .disabled(!isEnabled)
    }
}

struct TopRoundedShape: Shape {
    let radius: CGFloat

    func path(in rect: CGRect) -> Path {
        Path(UIBezierPath(
            roundedRect: rect,
            byRoundingCorners: [.topLeft, .topRight],
            cornerRadii: CGSize(width: radius, height: radius)
        ).cgPath)
    }
}
