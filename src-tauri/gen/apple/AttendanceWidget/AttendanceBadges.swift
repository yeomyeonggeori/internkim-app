import SwiftUI

struct AttendanceOutlineBadge: View {
    let text: Text
    let border: Color
    let foreground: Color

    var body: some View {
        text
            .font(.system(size: 12, weight: .medium))
            .foregroundStyle(foreground)
            .lineLimit(1)
            .padding(.horizontal, 8)
            .frame(height: 20)
            .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(border, lineWidth: 1))
    }
}

struct AttendanceLocationChip: View {
    let location: WorkLocation
    let palette: AttendancePalette

    var body: some View {
        let rgb = AttendanceRGB(hex: location.color)
        AttendanceOutlineBadge(
            text: Text(location.name),
            border: palette.chipBorder(for: rgb),
            foreground: palette.chipText(for: rgb)
        )
    }
}

struct AttendanceColorMarker: View {
    let color: Color
    var height: CGFloat = 12

    var body: some View {
        Capsule().fill(color).frame(width: 3, height: height)
    }
}

struct AttendanceStatusLine: View {
    let entry: AttendanceEntry
    let palette: AttendancePalette

    var body: some View {
        HStack(spacing: 6) {
            if entry.today.isWorking {
                badge("Working")
                if let name = entry.today.location {
                    AttendanceLocationChip(
                        location: WorkLocation(name: name, color: entry.location(named: name)?.color),
                        palette: palette
                    )
                }
            } else if entry.isOnLeave {
                badge("On leave")
            } else if entry.today.segments.isEmpty {
                Text("Not clocked in")
                    .font(.system(size: 12))
                    .foregroundStyle(palette.mutedForeground)
                    .lineLimit(1)
            } else {
                badge("Clocked out")
            }
        }
        .frame(height: 20)
    }

    private func badge(_ key: LocalizedStringKey) -> some View {
        AttendanceOutlineBadge(text: Text(key), border: palette.border, foreground: palette.foreground)
    }
}
