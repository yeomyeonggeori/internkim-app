import SwiftUI

struct AttendanceActivityLook {
    private static let dayLength: TimeInterval = 24 * 60 * 60

    let state: AttendanceActivityAttributes.ContentState
    let palette = AttendancePalette.dark
    private let location: WorkLocation?
    private let dailyTargetMinutes: Int?

    init(state: AttendanceActivityAttributes.ContentState) {
        self.state = state
        let cache = AttendanceWidgetStore.credential().map { AttendanceWidgetCache.held(origin: $0.origin) }
        let registered = cache?.settings?.workLocations.first { $0.name == state.location }
        location = state.location.isEmpty ? nil : WorkLocation(name: state.location, color: registered?.color)
        dailyTargetMinutes = cache?.weeklyTarget?.dailyTargetMinutes
    }

    var locationColor: Color {
        palette.locationColor(location)
    }

    var locationName: Text {
        guard let location else { return Text("No work location") }
        return Text(verbatim: location.name)
    }

    var startTime: String {
        CompanyClock.time(of: state.startedMoment, in: .current)
    }

    @ViewBuilder
    var chip: some View {
        if let location {
            AttendanceLocationChip(location: location, palette: palette)
        }
    }

    var dayBar: some View {
        ProgressView(
            timerInterval: state.countingFrom...state.countingFrom.addingTimeInterval(Self.dayLength),
            countsDown: false,
            label: { EmptyView() },
            currentValueLabel: { EmptyView() }
        )
        .progressViewStyle(.linear)
        .tint(locationColor)
    }

    @ViewBuilder
    var minimalMark: some View {
        if let dailyTargetMinutes, dailyTargetMinutes > 0 {
            ProgressView(
                timerInterval: state.countingFrom...state.countingFrom.addingTimeInterval(TimeInterval(dailyTargetMinutes * 60)),
                countsDown: false,
                label: { EmptyView() },
                currentValueLabel: { EmptyView() }
            )
            .progressViewStyle(.circular)
            .tint(locationColor)
        } else {
            AttendanceColorMarker(color: locationColor, height: 14)
        }
    }
}
