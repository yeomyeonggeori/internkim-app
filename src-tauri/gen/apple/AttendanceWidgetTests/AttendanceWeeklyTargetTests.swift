import XCTest

final class AttendanceWeeklyTargetTests: XCTestCase {
    private func answer(_ json: String) throws -> AttendanceWorkPolicy {
        try JSONDecoder().decode(AttendanceWorkPolicy.self, from: Data(json.utf8))
    }

    private func revision(_ effectiveDate: String, mode: String = "fixed", daily: Int = 480, weekdays: String = "[1,2,3,4,5]") -> String {
        """
        {"effectiveDate":"\(effectiveDate)","workMode":"\(mode)","workingWeekdays":\(weekdays),"dailyTargetMinutes":\(daily),\
        "weeklyTargetMinutes":0,"referenceStartTime":"09:00","fixedStartTime":"09:00","fixedEndTime":"18:00",\
        "coreTimeEnabled":false,"coreStartTime":"10:00","coreEndTime":"16:00","breakPeriods":[],\
        "nightStartTime":"22:00","nightEndTime":"06:00"}
        """
    }

    private func policy(_ revisions: [String]) -> String {
        """
        {"timeZone":"Asia/Seoul","workMode":"fixed","policy":{"version":1,"revisions":[\(revisions.joined(separator: ","))]},\
        "people":[{"personID":"person-1","workHours":null,"minimumDailyMinutes":null}]}
        """
    }

    func testTheTargetIsTheDailyTargetTimesTheWorkingWeekdays() throws {
        let target = try XCTUnwrap(AttendanceWeeklyTarget.of(answer(policy([revision("2026-01-01")])), on: "2026-12-16"))

        XCTAssertEqual(target, AttendanceWeeklyTarget(dailyTargetMinutes: 480, workingWeekdays: [1, 2, 3, 4, 5]))
        XCTAssertEqual(target.targetMinutes, 2400)
        XCTAssertEqual(target.scaleMinutes, 3000)
    }

    func testTheRevisionInEffectOnTheDayIsChosen() throws {
        let decoded = try answer(policy([revision("2027-01-01", daily: 420), revision("2026-01-01")]))

        XCTAssertEqual(AttendanceWeeklyTarget.of(decoded, on: "2026-12-16")?.dailyTargetMinutes, 480)
        XCTAssertEqual(AttendanceWeeklyTarget.of(decoded, on: "2027-01-01")?.dailyTargetMinutes, 420)
    }

    func testADayBeforeEveryRevisionTakesTheEarliest() throws {
        let decoded = try answer(policy([revision("2026-06-01", daily: 450)]))

        XCTAssertEqual(AttendanceWeeklyTarget.of(decoded, on: "2026-01-02")?.dailyTargetMinutes, 450)
    }

    func testAutonomousWorkHasNoTarget() throws {
        XCTAssertNil(AttendanceWeeklyTarget.of(try answer(policy([revision("2026-01-01", mode: "autonomous")])), on: "2026-12-16"))
    }

    func testNoDailyTargetHasNoTarget() throws {
        XCTAssertNil(AttendanceWeeklyTarget.of(try answer(policy([revision("2026-01-01", daily: 0)])), on: "2026-12-16"))
    }

    func testACompanyWithoutAPolicyHasNoTarget() throws {
        let decoded = try answer(#"{"timeZone":"Asia/Seoul","workMode":"fixed","policy":null,"people":[]}"#)

        XCTAssertNil(AttendanceWeeklyTarget.of(decoded, on: "2026-12-16"))
    }
}
