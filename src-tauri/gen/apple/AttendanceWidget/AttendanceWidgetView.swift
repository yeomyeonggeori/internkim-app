import SwiftUI
import WidgetKit

struct AttendanceWidgetView: View {
    @Environment(\.widgetFamily) private var family
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.widgetRenderingMode) private var renderingMode

    let entry: AttendanceEntry

    var body: some View {
        content
            .containerBackground(for: .widget) { look.surface }
            .widgetURL(AttendancePageLink.url)
    }

    @ViewBuilder
    private var content: some View {
        if let failure = entry.failure {
            Text(verbatim: failure)
                .font(.system(size: 12))
                .foregroundStyle(look.palette.mutedForeground)
                .multilineTextAlignment(.center)
                .lineLimit(3)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if family != .systemSmall, entry.isChoosingLocation, !entry.isOnLeave, !entry.hasUnclosedEarlierClockIn, !entry.offeredLocations.isEmpty {
            AttendanceLocationPicker(
                locations: entry.offeredLocations,
                isMoving: entry.today.isWorking,
                palette: look.palette
            )
        } else if family == .systemLarge {
            AttendanceLargeLayout(entry: entry, look: look)
        } else if family == .systemMedium {
            AttendanceMediumLayout(entry: entry, look: look)
        } else {
            AttendanceSmallLayout(entry: entry, look: look)
        }
    }

    private var look: AttendanceLook {
        AttendanceLook.of(entry, scheme: colorScheme, isFullColor: renderingMode == .fullColor)
    }
}
