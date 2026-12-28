import SwiftUI

struct AttendanceActionRow: View {
    private static let disabledOpacity = 0.5
    private static let chevronOpacity = 0.6

    let entry: AttendanceEntry
    let palette: AttendancePalette
    let showsSecondary: Bool

    var body: some View {
        HStack(spacing: 8) {
            actions
        }
        .frame(height: 34)
    }

    @ViewBuilder
    private var actions: some View {
        if entry.today.isWorking {
            if showsSecondary, !entry.offeredLocations.isEmpty {
                Button(intent: ShowLocationsIntent()) {
                    outline { Text("Move work location").lineLimit(1) }
                }
                .buttonStyle(.plain)
            }
            Button(intent: HomeClockOutIntent()) { primary(Text("Clock out")) }
                .buttonStyle(.plain)
        } else if entry.isOnLeave || entry.hasUnclosedEarlierClockIn {
            primary(Text("Clock in"))
        } else if entry.locations.isEmpty {
            primary(Text("Clock in"), fill: palette.primary.opacity(Self.disabledOpacity))
        } else {
            if showsSecondary, !entry.offeredLocations.isEmpty, let location = entry.defaultWorkplace.location {
                Button(intent: ShowLocationsIntent()) {
                    outline { selector(for: location) }
                }
                .buttonStyle(.plain)
            }
            Button(intent: ClockInIntent(location: entry.defaultWorkplace.location?.name)) { primary(Text("Clock in")) }
                .buttonStyle(.plain)
        }
    }

    private func selector(for location: WorkLocation) -> some View {
        HStack(spacing: 6) {
            AttendanceColorMarker(color: palette.locationColor(location))
            Text(location.name).lineLimit(1)
            Image(systemName: "chevron.down")
                .font(.system(size: 11, weight: .semibold))
                .opacity(Self.chevronOpacity)
        }
    }

    private func primary(_ label: Text, fill: Color? = nil) -> some View {
        label
            .font(.system(size: 14, weight: .medium))
            .foregroundStyle(palette.primaryForeground)
            .lineLimit(1)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(fill ?? palette.primary, in: RoundedRectangle(cornerRadius: 8))
    }

    private func outline<Label: View>(@ViewBuilder _ label: () -> Label) -> some View {
        label()
            .font(.system(size: 14, weight: .medium))
            .foregroundStyle(palette.foreground)
            .padding(.horizontal, 8)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(palette.surface, in: RoundedRectangle(cornerRadius: 8))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(palette.border, lineWidth: 1))
    }
}

struct AttendanceNoticeLine: View {
    let entry: AttendanceEntry
    let palette: AttendancePalette

    var body: some View {
        if let message = Self.message(for: entry) {
            message
                .font(.system(size: 11))
                .foregroundStyle(palette.destructive)
                .lineLimit(1)
                .truncationMode(.tail)
        }
    }

    static func message(for entry: AttendanceEntry) -> Text? {
        if let refusal = entry.refusal { return Text(verbatim: refusal) }
        guard !entry.today.isWorking, !entry.isOnLeave, !entry.hasUnclosedEarlierClockIn, entry.locations.isEmpty else { return nil }
        return Text("No work location registered")
    }
}
