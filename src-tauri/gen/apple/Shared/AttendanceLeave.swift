import Foundation

struct AttendanceCurrent: Decodable {
    let activeLeave: AttendanceActiveLeave?
    let latestEvent: AttendanceEvent?

    var latestClockInAt: String? {
        guard let latestEvent, latestEvent.kind == "clock_in" else { return nil }
        return latestEvent.occurredAt
    }
}

struct AttendanceActiveLeave: Codable, Equatable {
    let kindName: String?
    let startsAt: String
    let endsAt: String

    func covers(_ moment: Date) -> Bool {
        guard let start = AttendanceToday.moment(startsAt), let end = AttendanceToday.moment(endsAt) else { return false }
        return start <= moment && moment < end
    }

    func boundaries(after now: Date, before limit: Date) -> [Date] {
        [AttendanceToday.moment(startsAt), AttendanceToday.moment(endsAt)]
            .compactMap { $0 }
            .filter { $0 > now && $0 < limit }
    }

    func span(on now: Date, in timeZone: TimeZone) -> AttendanceLeaveSpan? {
        guard let start = AttendanceToday.moment(startsAt), let end = AttendanceToday.moment(endsAt) else { return nil }
        let today = CompanyClock.day(of: now, in: timeZone)
        let startTime = CompanyClock.day(of: start, in: timeZone) < today ? "00:00" : CompanyClock.time(of: start, in: timeZone)
        let endTime = CompanyClock.day(of: end, in: timeZone) > today ? "24:00" : CompanyClock.time(of: end, in: timeZone)
        let minutes = AttendanceToday.localMinutes(endTime) - AttendanceToday.localMinutes(startTime)
        guard minutes > 0 else { return nil }
        return AttendanceLeaveSpan(
            startTime: startTime,
            endTime: endTime,
            minutes: minutes,
            widthPercent: AttendanceToday.dayWidthPercent(startTime, endTime)
        )
    }
}

struct AttendanceLeaveSpan: Equatable {
    let startTime: String
    let endTime: String
    let minutes: Int
    let widthPercent: Double

    var isWholeDay: Bool {
        startTime == "00:00" && endTime == "24:00"
    }
}
