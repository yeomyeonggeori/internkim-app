import XCTest

final class AttendanceLeaveTests: XCTestCase {
    private let seoul = TimeZone(identifier: "Asia/Seoul")!

    private func current(_ activeLeave: String) throws -> AttendanceCurrent {
        let json = """
        {"memberID":"member-1","email":"member1@example.com","companyID":"company-1","timeZone":"Asia/Seoul",\
        "serverTime":"2026-12-16T01:00:00Z","backdatedAfterMinutes":60,"workLocations":[],\
        "authorization":{"isAdmin":false,"teamViewVisibleToAll":true},"todayEvents":[],"latestEvent":null,\
        "activeLeave":\(activeLeave)}
        """
        return try JSONDecoder().decode(AttendanceCurrent.self, from: Data(json.utf8))
    }

    private func moment(_ written: String) throws -> Date {
        try XCTUnwrap(AttendanceToday.moment(written))
    }

    func testNoActiveLeaveDecodesAsNone() throws {
        XCTAssertNil(try current("null").activeLeave)
    }

    func testAnActiveLeaveDecodesItsKindAndSpan() throws {
        let leave = try XCTUnwrap(current("""
        {"leaveID":"leave-1","kindID":"annual","kindName":"연차","days":1,\
        "startsAt":"2026-12-16T00:00:00+09:00","endsAt":"2026-12-17T00:00:00+09:00"}
        """).activeLeave)

        XCTAssertEqual(leave, AttendanceActiveLeave(
            kindName: "연차",
            startsAt: "2026-12-16T00:00:00+09:00",
            endsAt: "2026-12-17T00:00:00+09:00"
        ))
    }

    func testAnUnnamedKindDecodes() throws {
        let leave = try XCTUnwrap(current("""
        {"leaveID":"leave-1","kindID":"annual","kindName":null,"days":0.5,\
        "startsAt":"2026-12-16T09:00:00+09:00","endsAt":"2026-12-16T13:00:00+09:00"}
        """).activeLeave)

        XCTAssertNil(leave.kindName)
    }

    func testAWholeDayLeaveFillsTheDay() throws {
        let leave = AttendanceActiveLeave(kindName: nil, startsAt: "2026-12-16T00:00:00+09:00", endsAt: "2026-12-17T00:00:00+09:00")
        let now = try moment("2026-12-16T10:00:00+09:00")

        XCTAssertTrue(leave.covers(now))
        let span = try XCTUnwrap(leave.span(on: now, in: seoul))
        XCTAssertEqual(span, AttendanceLeaveSpan(startTime: "00:00", endTime: "24:00", minutes: 1440, widthPercent: 100))
        XCTAssertTrue(span.isWholeDay)
    }

    func testALeaveRunningPastBothEndsOfTodayIsWholeDay() throws {
        let leave = AttendanceActiveLeave(kindName: nil, startsAt: "2026-12-15T00:00:00+09:00", endsAt: "2026-12-18T00:00:00+09:00")

        XCTAssertEqual(try XCTUnwrap(leave.span(on: moment("2026-12-16T10:00:00+09:00"), in: seoul)).isWholeDay, true)
    }

    func testAHalfDayLeaveSpansItsHours() throws {
        let leave = AttendanceActiveLeave(kindName: nil, startsAt: "2026-12-16T09:00:00+09:00", endsAt: "2026-12-16T13:00:00+09:00")
        let span = try XCTUnwrap(leave.span(on: moment("2026-12-16T10:00:00+09:00"), in: seoul))

        XCTAssertEqual(span.startTime, "09:00")
        XCTAssertEqual(span.endTime, "13:00")
        XCTAssertEqual(span.minutes, 240)
        XCTAssertFalse(span.isWholeDay)
    }

    func testTheTimelineRedrawsAtABoundaryStillAheadToday() throws {
        let leave = AttendanceActiveLeave(kindName: nil, startsAt: "2026-12-16T13:00:00+09:00", endsAt: "2026-12-16T18:00:00+09:00")
        let endOfDay = try moment("2026-12-17T00:00:00+09:00")

        XCTAssertEqual(
            leave.boundaries(after: try moment("2026-12-16T10:00:00+09:00"), before: endOfDay),
            [try moment("2026-12-16T13:00:00+09:00"), try moment("2026-12-16T18:00:00+09:00")]
        )
        XCTAssertEqual(
            leave.boundaries(after: try moment("2026-12-16T14:00:00+09:00"), before: endOfDay),
            [try moment("2026-12-16T18:00:00+09:00")]
        )
    }

    func testABoundaryAfterTheRefreshIsLeftToTheRefresh() throws {
        let leave = AttendanceActiveLeave(kindName: nil, startsAt: "2026-12-16T00:00:00+09:00", endsAt: "2026-12-17T00:00:00+09:00")
        let endOfDay = try moment("2026-12-17T00:00:00+09:00")

        XCTAssertEqual(leave.boundaries(after: try moment("2026-12-16T10:00:00+09:00"), before: endOfDay), [])
    }

    func testALeaveThatHasEndedNoLongerCovers() throws {
        let leave = AttendanceActiveLeave(kindName: nil, startsAt: "2026-12-16T09:00:00+09:00", endsAt: "2026-12-16T13:00:00+09:00")

        XCTAssertFalse(leave.covers(try moment("2026-12-16T13:00:00+09:00")))
    }

    func testLatestEventDecodesUnclosedClockInOnly() throws {
        let clockedIn = """
        {"activeLeave":null,"latestEvent":{"id":"e1","kind":"clock_in","occurredAt":"2026-12-14T09:00:00+09:00","location":"Office"}}
        """
        let clockedOut = """
        {"activeLeave":null,"latestEvent":{"id":"e2","kind":"clock_out","occurredAt":"2026-12-14T18:00:00+09:00","location":null}}
        """
        XCTAssertEqual(try JSONDecoder().decode(AttendanceCurrent.self, from: Data(clockedIn.utf8)).latestClockInAt, "2026-12-14T09:00:00+09:00")
        XCTAssertNil(try JSONDecoder().decode(AttendanceCurrent.self, from: Data(clockedOut.utf8)).latestClockInAt)
    }
}
