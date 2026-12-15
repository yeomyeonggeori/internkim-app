import SwiftUI

struct AttendanceWeeklyStandard: View {
    private static let workedFill = Color(AttendanceRGB(red: 250, green: 204, blue: 21))

    let workedMinutes: Int
    let target: AttendanceWeeklyTarget
    let look: AttendanceLook

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .bottom) {
                VStack(alignment: .leading, spacing: 0) {
                    Text("Work standard")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(look.palette.foreground)
                    Text("This week")
                        .font(.system(size: 10))
                        .foregroundStyle(look.palette.mutedForeground)
                }
                Spacer(minLength: 8)
                AttendanceDurationText(minutes: workedMinutes, size: 16, color: look.palette.foreground)
            }
            GeometryReader { area in
                let targetX = area.size.width * targetShare
                ZStack(alignment: .topLeading) {
                    AttendanceTrack(
                        pieces: [AttendanceBarPiece(color: Self.workedFill, widthPercent: workedShare * 100)],
                        track: look.track
                    )
                    .offset(y: 3)
                    Capsule()
                        .fill(look.palette.foreground)
                        .frame(width: 2, height: 12)
                        .offset(x: targetX - 1)
                    targetLabel
                        .fixedSize()
                        .position(x: targetX, y: 23)
                }
            }
            .frame(height: 29)
            .padding(.top, 7)
        }
    }

    private var targetLabel: some View {
        Text("Standard hours \(hoursText(target.targetMinutes))")
            .font(.system(size: 9))
            .foregroundStyle(look.palette.mutedForeground)
            .lineLimit(1)
    }

    private func hoursText(_ minutes: Int) -> String {
        guard minutes % 60 != 0 else { return String(localized: "\(minutes / 60)h") }
        return String(localized: "\(minutes / 60)h \(minutes % 60)m")
    }

    private var targetShare: Double {
        guard target.scaleMinutes > 0 else { return 0 }
        return min(1, Double(target.targetMinutes) / Double(target.scaleMinutes))
    }

    private var workedShare: Double {
        guard target.scaleMinutes > 0 else { return 0 }
        return min(1, Double(workedMinutes) / Double(target.scaleMinutes))
    }
}
