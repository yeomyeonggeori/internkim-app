import Foundation

enum AttendanceWeek {
    private static let endOfDay = "24:00"

    static func listedFrom(now: Date, in timeZone: TimeZone) -> String {
        let calendar = companyCalendar(in: timeZone)
        let monday = startOfWeek(containing: now, calendar: calendar)
        let sundayBefore = calendar.date(byAdding: .day, value: -1, to: monday) ?? monday
        return CompanyClock.day(of: sundayBefore, in: timeZone)
    }

    static func earlierDaysMinutes(rows: [AttendanceRow], now: Date, in timeZone: TimeZone) -> Int {
        let calendar = companyCalendar(in: timeZone)
        let todayStart = calendar.startOfDay(for: now)
        var dayStart = startOfWeek(containing: now, calendar: calendar)
        var total = 0
        while dayStart < todayStart {
            guard let nextDayStart = calendar.date(byAdding: .day, value: 1, to: dayStart) else { break }
            let dayName = CompanyClock.day(of: dayStart, in: timeZone)
            let day = AttendanceToday.of(rows: rows, on: dayName, now: nextDayStart, in: timeZone)
            total += minutes(of: day, until: endOfDay)
            dayStart = nextDayStart
        }
        return total
    }

    static func minutes(of day: AttendanceToday, until localTime: String) -> Int {
        guard let open = day.activeSegment else { return day.workedMinutes }
        let openMinutes = AttendanceToday.localMinutes(localTime) - AttendanceToday.localMinutes(open.startTime)
        return day.workedMinutes + max(0, openMinutes)
    }

    private static func companyCalendar(in timeZone: TimeZone) -> Calendar {
        var calendar = Calendar(identifier: .iso8601)
        calendar.timeZone = timeZone
        return calendar
    }

    private static func startOfWeek(containing moment: Date, calendar: Calendar) -> Date {
        calendar.dateInterval(of: .weekOfYear, for: moment)?.start ?? calendar.startOfDay(for: moment)
    }
}
