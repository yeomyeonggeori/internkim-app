import SwiftUI

struct AttendanceLocationPicker: View {
    let locations: [WorkLocation]
    let isMoving: Bool
    let palette: AttendancePalette

    private static let shown = 6

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Group {
                    if isMoving {
                        Text("Where are you moving to?")
                    } else {
                        Text("Where are you clocking in?")
                    }
                }
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(palette.mutedForeground)
                Spacer(minLength: 0)
                Button(intent: HideLocationsIntent()) {
                    Label("Back", systemImage: "chevron.left").font(.system(size: 12))
                }
                .buttonStyle(.plain)
                .foregroundStyle(palette.mutedForeground)
            }
            Grid(horizontalSpacing: 6, verticalSpacing: 6) {
                ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                    GridRow {
                        ForEach(row, id: \.name) { location in
                            Button(intent: ClockInIntent(location: location.name)) {
                                name(of: location)
                            }
                            .buttonStyle(.plain)
                        }
                        ForEach(row.count..<perRow, id: \.self) { _ in
                            Color.clear.frame(maxWidth: .infinity, maxHeight: 1)
                        }
                    }
                }
            }
            .frame(maxHeight: .infinity)
        }
    }

    private var offered: [WorkLocation] {
        Array(locations.prefix(Self.shown))
    }

    private var perRow: Int {
        if offered.count <= 2 { return max(1, offered.count) }
        return offered.count <= 4 ? 2 : 3
    }

    private var rows: [[WorkLocation]] {
        stride(from: 0, to: offered.count, by: perRow).map { start in
            Array(offered[start..<min(start + perRow, offered.count)])
        }
    }

    private func name(of location: WorkLocation) -> some View {
        HStack(spacing: 6) {
            AttendanceColorMarker(color: palette.locationColor(location))
            Text(location.name).lineLimit(1)
        }
        .font(.system(size: 14, weight: .medium))
        .foregroundStyle(palette.foreground)
        .padding(.horizontal, 8)
        .frame(maxWidth: .infinity, minHeight: 34)
        .background(palette.surface, in: RoundedRectangle(cornerRadius: 8))
        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(palette.border, lineWidth: 1))
    }
}
