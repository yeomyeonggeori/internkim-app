import ActivityKit
import SwiftUI
import WidgetKit

struct AttendanceLiveActivity: Widget {
    private static let lockScreenBackground = Color(AttendanceRGB(red: 28, green: 28, blue: 30)).opacity(0.9)

    var body: some WidgetConfiguration {
        ActivityConfiguration(for: AttendanceActivityAttributes.self) { context in
            AttendanceLockScreenView(look: AttendanceActivityLook(state: context.state))
                .padding(16)
                .activityBackgroundTint(Self.lockScreenBackground)
                .activitySystemActionForegroundColor(.white)
        } dynamicIsland: { context in
            let look = AttendanceActivityLook(state: context.state)
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    look.chip
                }
                DynamicIslandExpandedRegion(.trailing) {
                    WorkedSince(start: context.state.countingFrom, isCompact: false)
                        .font(.system(size: 20, weight: .semibold).monospacedDigit())
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.trailing)
                        .lineLimit(1)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    look.dayBar.padding(.top, 10)
                }
            } compactLeading: {
                HStack(spacing: 6) {
                    AttendanceColorMarker(color: look.locationColor, height: 14)
                    Text("Working")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.white)
                }
            } compactTrailing: {
                WorkedSince(start: context.state.countingFrom, isCompact: true)
                    .font(.system(size: 15, weight: .medium, design: .monospaced).monospacedDigit())
                    .foregroundStyle(.white)
                    .frame(maxWidth: 56)
            } minimal: {
                look.minimalMark
            }
        }
    }
}

private struct AttendanceLockScreenView: View {
    let look: AttendanceActivityLook

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 6) {
                AttendanceOutlineBadge(text: Text("Working"), border: look.palette.border, foreground: look.palette.foreground)
                look.chip
                Spacer(minLength: 8)
                WorkedSince(start: look.state.countingFrom, isCompact: false)
                    .font(.system(size: 28, weight: .semibold).monospacedDigit())
                    .foregroundStyle(.white)
                    .lineLimit(1)
            }
            look.dayBar
            HStack(spacing: 5) {
                AttendanceColorMarker(color: look.locationColor)
                look.locationName.foregroundStyle(look.palette.foreground)
                Text(verbatim: "\(look.startTime) – ").foregroundColor(look.palette.mutedForeground)
                    + Text("now").foregroundColor(look.palette.mutedForeground.opacity(0.7))
            }
            .font(.system(size: 12).monospacedDigit())
            .lineLimit(1)
        }
    }
}

private struct WorkedSince: View {
    let start: Date
    let isCompact: Bool

    var body: some View {
        if #available(iOS 18.0, *) {
            if isCompact {
                Text(.currentDate, format: .timer(countingUpIn: start..<Date.distantFuture, maxPrecision: .seconds(60)))
            } else {
                Text(.currentDate, format: .offset(to: start, allowedFields: [.hour, .minute], maxFieldCount: 2, sign: .never))
            }
        } else {
            Text(start, style: .relative)
        }
    }
}
