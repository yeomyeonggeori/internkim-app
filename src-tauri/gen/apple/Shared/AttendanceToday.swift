import Foundation

struct AttendanceSegment: Equatable {
    let location: String?
    let startTime: String
    let endTime: String?
    let workedMinutes: Int
    let isOpen: Bool
    let clockInTime: String
    let clockInAt: Date
    let clockOutTime: String?
}

struct AttendanceBar: Equatable {
    let location: String?
    let widthPercent: Double
}

struct AttendanceToday: Equatable {
    var segments: [AttendanceSegment] = []

    private static let minutesPerDay = 1440

    var workedMinutes: Int {
        segments.reduce(0) { $0 + $1.workedMinutes }
    }

    var activeSegment: AttendanceSegment? {
        segments.last { $0.isOpen }
    }

    var isWorking: Bool {
        activeSegment != nil
    }

    var location: String? {
        activeSegment?.location
    }

    var clockInTime: String? {
        segments.last?.clockInTime
    }

    var clockOutTime: String? {
        segments.last { $0.clockOutTime != nil }?.clockOutTime
    }

    func elapsedMinutes(at now: Date) -> Int {
        guard let active = activeSegment else { return workedMinutes }
        let elapsed = now.timeIntervalSince(active.clockInAt) / 60
        return workedMinutes + max(0, Int(elapsed.rounded()))
    }

    func bars(currentTime: String) -> [AttendanceBar] {
        segments.map { segment in
            let end = segment.isOpen ? currentTime : (segment.endTime ?? segment.startTime)
            return AttendanceBar(location: segment.location, widthPercent: Self.dayWidthPercent(segment.startTime, end))
        }
    }

    static func of(rows: [AttendanceRow], now: Date, in timeZone: TimeZone) -> AttendanceToday {
        of(rows: rows, on: CompanyClock.day(of: now, in: timeZone), now: now, in: timeZone)
    }

    static func of(rows: [AttendanceRow], on today: String, now: Date, in timeZone: TimeZone) -> AttendanceToday {
        let ordered = rows.sorted { $0.occurredAt < $1.occurredAt }.compactMap { PlacedRow($0, in: timeZone) }
        var segments: [AttendanceSegment] = []
        var open: PlacedRow?

        for placed in ordered {
            if placed.row.kind == "clock_in" {
                if let started = open, !outlivedItsDay(started.moment, placed.moment),
                   let segment = closedSegment(on: today, from: started, to: placed, clockOutTime: nil) {
                    segments.append(segment)
                }
                open = placed
                continue
            }
            guard let started = open else { continue }
            if !outlivedItsDay(started.moment, placed.moment),
               let segment = closedSegment(on: today, from: started, to: placed, clockOutTime: placed.time) {
                segments.append(segment)
            }
            open = nil
        }

        if let started = open, minutesBetween(started.moment, now) <= minutesPerDay,
           let segment = openSegment(on: today, from: started) {
            segments.append(segment)
        }
        return AttendanceToday(segments: segments)
    }

    private static func closedSegment(
        on day: String,
        from clockIn: PlacedRow,
        to end: PlacedRow,
        clockOutTime: String?
    ) -> AttendanceSegment? {
        if day < clockIn.day || day > end.day { return nil }
        let startTime = day == clockIn.day ? clockIn.time : "00:00"
        let endTime = day == end.day ? end.time : "24:00"
        let worked = localMinutes(endTime) - localMinutes(startTime)
        guard worked > 0 else { return nil }
        return AttendanceSegment(
            location: clockIn.row.location,
            startTime: startTime,
            endTime: endTime,
            workedMinutes: worked,
            isOpen: false,
            clockInTime: clockIn.time,
            clockInAt: clockIn.moment,
            clockOutTime: clockOutTime
        )
    }

    private static func openSegment(on day: String, from clockIn: PlacedRow) -> AttendanceSegment? {
        if day < clockIn.day { return nil }
        let startTime = day == clockIn.day ? clockIn.time : "00:00"
        return AttendanceSegment(
            location: clockIn.row.location,
            startTime: startTime,
            endTime: nil,
            workedMinutes: 0,
            isOpen: true,
            clockInTime: clockIn.time,
            clockInAt: clockIn.moment,
            clockOutTime: nil
        )
    }

    private static func outlivedItsDay(_ start: Date, _ end: Date) -> Bool {
        minutesBetween(start, end) > minutesPerDay
    }

    private static func minutesBetween(_ start: Date, _ end: Date) -> Int {
        guard end > start else { return 0 }
        return Int((end.timeIntervalSince(start) / 60).rounded())
    }

    static func dayWidthPercent(_ startTime: String, _ endTime: String) -> Double {
        let start = clamp(localMinutes(startTime))
        let end = clamp(max(start, localMinutes(endTime)))
        return min(100, max(1, Double(end - start) / Double(minutesPerDay) * 100))
    }

    private static func clamp(_ minutes: Int) -> Int {
        min(minutesPerDay, max(0, minutes))
    }

    static func localMinutes(_ localTime: String) -> Int {
        let parts = localTime.split(separator: ":").compactMap { Int($0) }
        let hours = parts.first ?? 0
        let minutes = parts.count > 1 ? parts[1] : 0
        return hours * 60 + minutes
    }

    static func minutesLeftInDay(after localTime: String) -> Int {
        minutesPerDay - clamp(localMinutes(localTime))
    }

    static func moment(_ written: String) -> Date? {
        let withFraction = ISO8601DateFormatter()
        withFraction.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let found = withFraction.date(from: written) { return found }
        let plain = ISO8601DateFormatter()
        plain.formatOptions = [.withInternetDateTime]
        return plain.date(from: written)
    }
}

private struct PlacedRow {
    let row: AttendanceRow
    let moment: Date
    let day: String
    let time: String

    init?(_ row: AttendanceRow, in timeZone: TimeZone) {
        guard let moment = AttendanceToday.moment(row.occurredAt) else { return nil }
        self.row = row
        self.moment = moment
        day = CompanyClock.day(of: moment, in: timeZone)
        time = CompanyClock.time(of: moment, in: timeZone)
    }
}

enum CompanyClock {
    static func day(of moment: Date, in timeZone: TimeZone) -> String {
        formatted(moment, "yyyy-MM-dd", timeZone)
    }

    static func time(of moment: Date, in timeZone: TimeZone) -> String {
        formatted(moment, "HH:mm", timeZone)
    }

    private static func formatted(_ moment: Date, _ pattern: String, _ timeZone: TimeZone) -> String {
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .iso8601)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = timeZone
        formatter.dateFormat = pattern
        return formatter.string(from: moment)
    }
}
