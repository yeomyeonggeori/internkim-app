import SwiftUI

struct AttendanceShiftRows: View {
    private static let nowOpacity = 0.7
    private static let timesSmallestScale = 0.85
    private static let nameMinimumWidthInCharacters: CGFloat = 2.2

    let entry: AttendanceEntry
    let palette: AttendancePalette
    let fontSize: CGFloat
    let spacing: CGFloat
    let maximumRows: Int
    var showsCompactDuration = false

    var body: some View {
        if entry.today.segments.isEmpty && entry.leaveSpan == nil {
            Text("No work today yet")
                .font(.system(size: fontSize))
                .foregroundStyle(palette.mutedForeground)
                .lineLimit(2)
        } else {
            VStack(alignment: .leading, spacing: spacing) {
                ForEach(Array(entry.today.segments.suffix(maximumRows).enumerated()), id: \.offset) { _, segment in
                    shiftRow(segment)
                }
                if let span = entry.leaveSpan {
                    leaveRow(span)
                }
            }
        }
    }

    private func shiftRow(_ segment: AttendanceSegment) -> some View {
        row(
            marker: palette.locationColor(entry.location(named: segment.location)),
            name: segment.location.map { Text(verbatim: $0) } ?? Text("No work location"),
            times: times(of: segment),
            minutes: minutes(of: segment)
        )
    }

    private func leaveRow(_ span: AttendanceLeaveSpan) -> some View {
        row(
            marker: palette.destructive,
            name: entry.activeLeave?.kindName.map { Text(verbatim: $0) } ?? Text("Leave"),
            times: span.isWholeDay ? Text("All day") : Text(verbatim: "\(span.startTime) – \(span.endTime)"),
            minutes: span.isWholeDay ? nil : span.minutes
        )
    }

    private func row(marker: Color, name: Text, times: Text, minutes: Int?) -> some View {
        HStack(spacing: 5) {
            AttendanceColorMarker(color: marker)
            name
                .foregroundStyle(palette.foreground)
                .lineLimit(1)
                .truncationMode(.tail)
                .frame(minWidth: fontSize * Self.nameMinimumWidthInCharacters, alignment: .leading)
            times
                .foregroundStyle(palette.mutedForeground)
                .lineLimit(1)
                .minimumScaleFactor(Self.timesSmallestScale)
                .layoutPriority(1)
            Spacer(minLength: 2)
            if let minutes {
                duration(minutes).layoutPriority(2)
            }
        }
        .font(.system(size: fontSize).monospacedDigit())
    }

    @ViewBuilder
    private func duration(_ minutes: Int) -> some View {
        if showsCompactDuration {
            Text(verbatim: AttendanceDurationFormat.compact(minutes: minutes))
                .font(.system(size: fontSize, weight: .medium, design: .monospaced).monospacedDigit())
                .foregroundStyle(palette.foreground)
                .lineLimit(1)
                .fixedSize()
        } else {
            AttendanceDurationText(minutes: minutes, size: fontSize, color: palette.foreground, weight: .medium)
        }
    }

    private func times(of segment: AttendanceSegment) -> Text {
        guard segment.isOpen else {
            return Text(verbatim: "\(segment.startTime) – \(segment.endTime ?? segment.startTime)")
        }
        return Text(verbatim: "\(segment.startTime) – ") + Text("now").foregroundColor(palette.mutedForeground.opacity(Self.nowOpacity))
    }

    private func minutes(of segment: AttendanceSegment) -> Int {
        guard segment.isOpen else { return segment.workedMinutes }
        return max(0, AttendanceToday.localMinutes(entry.currentTime) - AttendanceToday.localMinutes(segment.startTime))
    }
}
