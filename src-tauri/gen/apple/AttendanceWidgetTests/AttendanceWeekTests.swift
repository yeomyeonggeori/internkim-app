import XCTest

final class AttendanceWeekTests: XCTestCase {
    private let seoul = TimeZone(identifier: "Asia/Seoul")!

    private func moment(_ written: String) throws -> Date {
        try XCTUnwrap(AttendanceToday.moment(written))
    }

    private func row(_ kind: String, _ occurredAt: String, _ location: String? = "본사") -> AttendanceRow {
        AttendanceRow(eventID: "\(kind)-\(occurredAt)", kind: kind, occurredAt: occurredAt, location: kind == "clock_in" ? location : nil)
    }

    private func weekTotal(_ rows: [AttendanceRow], at now: Date) -> Int {
        let today = AttendanceToday.of(rows: rows, now: now, in: seoul)
        return AttendanceWeek.earlierDaysMinutes(rows: rows, now: now, in: seoul)
            + AttendanceWeek.minutes(of: today, until: CompanyClock.time(of: now, in: seoul))
    }

    func testMidweekListsFromTheSundayBeforeMonday() throws {
        let wednesday = try moment("2026-12-16T10:00:00+09:00")
        XCTAssertEqual(AttendanceWeek.listedFrom(now: wednesday, in: seoul), "2026-12-13")
    }

    func testMondayListsYesterday() throws {
        let monday = try moment("2026-12-14T10:00:00+09:00")
        XCTAssertEqual(AttendanceWeek.listedFrom(now: monday, in: seoul), "2026-12-13")
    }

    func testTheWeekSumsEachDayFromMondayAndCountsTodayUpToNow() throws {
        let rows = [
            row("clock_in", "2026-12-13T09:00:00+09:00"),
            row("clock_out", "2026-12-13T18:00:00+09:00"),
            row("clock_in", "2026-12-14T09:00:00+09:00"),
            row("clock_out", "2026-12-14T18:00:00+09:00"),
            row("clock_in", "2026-12-15T09:00:00+09:00"),
            row("clock_in", "2026-12-15T13:00:00+09:00", "재택"),
            row("clock_out", "2026-12-15T17:30:00+09:00"),
            row("clock_in", "2026-12-16T09:00:00+09:00")
        ]
        let now = try moment("2026-12-16T14:00:00+09:00")

        XCTAssertEqual(AttendanceWeek.earlierDaysMinutes(rows: rows, now: now, in: seoul), 540 + 240 + 270)
        XCTAssertEqual(weekTotal(rows, at: now), 540 + 240 + 270 + 300)
    }

    func testSundayBeforeTheWeekIsLeftOutOnMonday() throws {
        let rows = [
            row("clock_in", "2026-12-13T09:00:00+09:00"),
            row("clock_out", "2026-12-13T18:00:00+09:00"),
            row("clock_in", "2026-12-14T09:00:00+09:00")
        ]
        let now = try moment("2026-12-14T10:00:00+09:00")

        XCTAssertEqual(AttendanceWeek.earlierDaysMinutes(rows: rows, now: now, in: seoul), 0)
        XCTAssertEqual(weekTotal(rows, at: now), 60)
    }

    func testAShiftOverMidnightIsSplitBetweenTheTwoDays() throws {
        let rows = [
            row("clock_in", "2026-12-14T22:00:00+09:00"),
            row("clock_out", "2026-12-15T02:00:00+09:00")
        ]
        let now = try moment("2026-12-15T10:00:00+09:00")

        XCTAssertEqual(AttendanceWeek.earlierDaysMinutes(rows: rows, now: now, in: seoul), 120)
        XCTAssertEqual(weekTotal(rows, at: now), 240)
    }

    func testASundayNightShiftEndingOnMondayCountsOnlyItsMondayPart() throws {
        let rows = [
            row("clock_in", "2026-12-13T22:00:00+09:00"),
            row("clock_out", "2026-12-14T02:00:00+09:00")
        ]
        let now = try moment("2026-12-16T10:00:00+09:00")

        XCTAssertEqual(weekTotal(rows, at: now), 120)
    }

    func testAnOpenShiftThatStartedYesterdayCountsTodayOnlyFromMidnight() throws {
        let rows = [row("clock_in", "2026-12-14T22:00:00+09:00")]
        let now = try moment("2026-12-15T01:00:00+09:00")

        XCTAssertEqual(weekTotal(rows, at: now), 120 + 60)
    }
}
