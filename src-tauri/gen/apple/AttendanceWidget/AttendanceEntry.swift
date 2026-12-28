import WidgetKit

struct AttendanceEntry: TimelineEntry {
    var date: Date
    let today: AttendanceToday
    let locations: [WorkLocation]
    let configuredWorkplace: String?
    let timeZone: TimeZone
    let failure: String?
    var refusal: String?
    var isChoosingLocation = false
    var personName: String? = nil
    var activeLeave: AttendanceActiveLeave? = nil
    var latestClockInAt: String? = nil
    var weekEarlierMinutes = 0
    var weeklyTarget: AttendanceWeeklyTarget? = nil

    var workedMinutes: Int {
        today.elapsedMinutes(at: date)
    }

    var currentTime: String {
        CompanyClock.time(of: date, in: timeZone)
    }

    var weekWorkedMinutes: Int {
        weekEarlierMinutes + AttendanceWeek.minutes(of: today, until: currentTime)
    }

    var isOnLeave: Bool {
        guard !today.isWorking, let activeLeave else { return false }
        return activeLeave.covers(date)
    }

    var hasUnclosedEarlierClockIn: Bool {
        guard !today.isWorking, let latestClockInAt,
              let started = AttendanceToday.moment(latestClockInAt) else { return false }
        return CompanyClock.day(of: started, in: timeZone) < CompanyClock.day(of: date, in: timeZone)
    }

    var leaveSpan: AttendanceLeaveSpan? {
        guard isOnLeave else { return nil }
        return activeLeave?.span(on: date, in: timeZone)
    }

    var defaultWorkplace: AttendanceDefaultWorkplace {
        AttendanceDefaultWorkplace.of(configured: configuredWorkplace, among: locations)
    }

    var offeredLocations: [WorkLocation] {
        AttendanceLocationOffer.offered(for: today, defaultLocation: defaultWorkplace.location, among: locations)
    }

    func location(named name: String?) -> WorkLocation? {
        guard let name else { return nil }
        return locations.first { $0.name == name }
    }

    func at(_ moment: Date, refusal: String? = nil, isChoosingLocation: Bool = false) -> AttendanceEntry {
        var moved = self
        moved.date = moment
        moved.refusal = refusal
        moved.isChoosingLocation = isChoosingLocation
        return moved
    }

    static func nothingYet(_ date: Date = Date()) -> AttendanceEntry {
        AttendanceEntry(
            date: date,
            today: AttendanceToday(),
            locations: [],
            configuredWorkplace: nil,
            timeZone: .current,
            failure: nil
        )
    }
}
