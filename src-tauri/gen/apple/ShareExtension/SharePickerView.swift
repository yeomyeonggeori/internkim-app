import SwiftUI

struct SharePickerView: View {
    @ObservedObject var flow: ShareFlow
    @ObservedObject var destinations: ShareDestinations
    @ObservedObject var sending: ShareSending

    @State private var query = ""
    @State private var detent: ShareSheetDetent = .resting
    @State private var detentBeforeTyping: ShareSheetDetent = .resting
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @FocusState private var searching: Bool
    @FocusState private var writing: Bool

    var body: some View {
        ZStack(alignment: .bottom) {
            ShareOutsideTap(action: leave)
            ShareDetentSheet(detent: sheetDetent, isLocked: sending.isSending || isTyping, dismiss: flow.cancel) {
                header
                searchField
                if !flow.selection.isEmpty {
                    ShareSelectionStrip(
                        recipients: flow.selection.recipients,
                        picture: destinations.picture,
                        isEnabled: !sending.isSending,
                        remove: flow.toggle
                    )
                }
            } list: {
                content
            } footer: {
                if !flow.selection.isEmpty, !searching {
                    SharePickerFooter(flow: flow, sending: sending, writing: $writing)
                }
            }
        }
        .closesKeyboard(isTyping: isTyping, close: closeKeyboard)
        .hidesKeyboardSuggestions()
        .accessibilityAction(.escape, leave)
        .onChange(of: isTyping, perform: followKeyboard)
    }

    private var isTyping: Bool { searching || writing }

    private var sheetDetent: Binding<ShareSheetDetent> {
        Binding(
            get: { detent },
            set: { next in
                guard !isTyping else {
                    if next == .resting { closeKeyboard() }
                    return
                }
                detent = next
            }
        )
    }

    private func closeKeyboard() {
        searching = false
        writing = false
    }

    private func followKeyboard(isTyping: Bool) {
        if isTyping { detentBeforeTyping = detent }
        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.25)) {
            detent = isTyping ? .expanded : detentBeforeTyping
        }
    }

    private func pick(_ recipient: ShareRecipient) {
        flow.toggle(recipient)
        query = ""
        closeKeyboard()
    }

    private func leave() {
        guard !sending.isSending else { return }
        guard !isTyping else {
            closeKeyboard()
            return
        }
        flow.cancel()
    }

    private var header: some View {
        Text("Choose where to send")
            .font(.headline)
            .foregroundColor(ShareLookColor.text)
            .accessibilityAddTraits(.isHeader)
            .frame(maxWidth: .infinity, minHeight: ShareLook.smallestTarget)
            .padding(.horizontal, 12)
            .padding(.vertical, 4)
            .overlay(Rectangle().fill(ShareLookColor.border).frame(height: 1), alignment: .bottom)
    }

    private var searchField: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .foregroundColor(ShareLookColor.secondary)
                .accessibilityHidden(true)
            TextField("Search names and channels", text: $query)
                .font(.body)
                .foregroundColor(ShareLookColor.text)
                .textInputAutocapitalization(.never)
                .disableAutocorrection(true)
                .focused($searching)
        }
        .padding(.horizontal, 12)
        .frame(minHeight: ShareLook.smallestTarget)
        .background(ShareLookColor.field)
        .onTapGesture { searching = true }
        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }

    @ViewBuilder
    private var content: some View {
        let found = destinations.list.matching(query)
        LazyVStack(alignment: .leading, spacing: 0) {
            if found.showsAgent {
                sectionTitle(Text("Ask internkim"))
                row(destinations.list.agent)
            }
            if !found.recent.isEmpty {
                sectionTitle(Text("Recent conversations"))
                ForEach(found.recent) { recipient in
                    row(recipient)
                }
            }
            listState(found: found)
        }
        .padding(.bottom, 16)
    }

    @ViewBuilder
    private func listState(found: ShareSearchResult) -> some View {
        if found.isEmpty {
            stateText(Text("No conversation matches."))
        } else if !destinations.hasListed && destinations.refreshFailed {
            VStack(spacing: 8) {
                stateText(Text("The conversations could not be loaded."))
                Button {
                    Task { await destinations.refresh() }
                } label: {
                    Text("Try again")
                        .font(.body.weight(.semibold))
                        .foregroundColor(ShareLookColor.text)
                        .frame(minWidth: ShareLook.smallestTarget, minHeight: ShareLook.smallestTarget)
                }
            }
            .frame(maxWidth: .infinity)
        } else if !destinations.hasListed {
            ProgressView()
                .frame(maxWidth: .infinity, minHeight: 60)
                .accessibilityLabel(Text("Loading"))
        }
    }

    private func stateText(_ text: Text) -> some View {
        text
            .font(.subheadline)
            .foregroundColor(ShareLookColor.secondary)
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 16)
            .padding(.top, 16)
    }

    private func sectionTitle(_ title: Text) -> some View {
        title
            .font(.caption)
            .foregroundColor(ShareLookColor.secondary)
            .padding(.horizontal, 16)
            .padding(.top, 10)
            .accessibilityAddTraits(.isHeader)
    }

    private func row(_ recipient: ShareRecipient) -> some View {
        SharePickerRow(
            recipient: recipient,
            picture: destinations.picture(of: recipient),
            isChecked: flow.selection.contains(recipient),
            isEnabled: !sending.isSending,
            toggle: { pick(recipient) }
        )
        .onAppear { destinations.askPicture(of: recipient) }
    }
}
