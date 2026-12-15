import SwiftUI

struct AttendanceHoursCaption: View {
    let palette: AttendancePalette

    var body: some View {
        Text("Hours worked")
            .font(.system(size: 11))
            .foregroundStyle(palette.mutedForeground)
            .lineLimit(1)
    }
}

struct AttendanceSmallLayout: View {
    let entry: AttendanceEntry
    let look: AttendanceLook

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            AttendanceStatusLine(entry: entry, palette: look.palette)
            AttendanceDurationText(minutes: entry.workedMinutes, size: 26, color: look.palette.foreground)
                .frame(height: 30)
                .padding(.top, 6)
            if AttendanceNoticeLine.message(for: entry) != nil {
                AttendanceNoticeLine(entry: entry, palette: look.palette)
            } else {
                AttendanceHoursCaption(palette: look.palette)
            }
            AttendanceDayBar(entry: entry, look: look)
                .padding(.top, 8)
            Spacer(minLength: 8)
            AttendanceActionRow(entry: entry, palette: look.palette, showsSecondary: false)
        }
    }
}

struct AttendanceMediumLayout: View {
    private static let summaryWidth: CGFloat = 150
    private static let maximumRows = 3

    let entry: AttendanceEntry
    let look: AttendanceLook

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 12) {
                VStack(alignment: .leading, spacing: 0) {
                    AttendanceStatusLine(entry: entry, palette: look.palette)
                    AttendanceDurationText(minutes: entry.workedMinutes, size: 28, color: look.palette.foreground)
                        .frame(height: 30)
                        .padding(.top, 4)
                    AttendanceHoursCaption(palette: look.palette)
                    AttendanceDayBar(entry: entry, look: look)
                        .padding(.top, 6)
                }
                .frame(width: Self.summaryWidth, alignment: .leading)
                AttendanceShiftRows(
                    entry: entry,
                    palette: look.palette,
                    fontSize: 11,
                    spacing: 4,
                    maximumRows: Self.maximumRows,
                    showsCompactDuration: true
                )
                .padding(.top, 2)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            Spacer(minLength: 4)
            AttendanceNoticeLine(entry: entry, palette: look.palette)
                .padding(.bottom, 4)
            AttendanceActionRow(entry: entry, palette: look.palette, showsSecondary: true)
        }
    }
}

struct AttendanceLargeLayout: View {
    private static let maximumRows = 5

    let entry: AttendanceEntry
    let look: AttendanceLook

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            AttendanceDayBar(entry: entry, look: look)
                .padding(.top, 12)
            AttendanceShiftRows(
                entry: entry,
                palette: look.palette,
                fontSize: 12,
                spacing: 6,
                maximumRows: Self.maximumRows
            )
            .padding(.top, 12)
            if let target = entry.weeklyTarget {
                Rectangle()
                    .fill(look.palette.border)
                    .frame(height: 1)
                    .padding(.top, 14)
                AttendanceWeeklyStandard(workedMinutes: entry.weekWorkedMinutes, target: target, look: look)
                    .padding(.top, 14)
            }
            Spacer(minLength: 8)
            AttendanceNoticeLine(entry: entry, palette: look.palette)
                .padding(.bottom, 4)
            AttendanceActionRow(entry: entry, palette: look.palette, showsSecondary: true)
        }
    }

    private var header: some View {
        HStack(alignment: .top, spacing: 12) {
            VStack(alignment: .leading, spacing: 6) {
                if let name = entry.personName, !name.isEmpty {
                    Text(verbatim: name)
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(look.palette.foreground)
                        .lineLimit(1)
                }
                AttendanceStatusLine(entry: entry, palette: look.palette)
            }
            Spacer(minLength: 0)
            VStack(alignment: .trailing, spacing: 0) {
                AttendanceDurationText(minutes: entry.workedMinutes, size: 34, color: look.palette.foreground)
                    .frame(height: 40)
                AttendanceHoursCaption(palette: look.palette)
            }
        }
    }
}
