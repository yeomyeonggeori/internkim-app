import XCTest

final class AttendanceDurationFormatTests: XCTestCase {
    func testTheCompactFormIsHoursWithoutALeadingZeroAndTwoDigitMinutes() {
        XCTAssertEqual(AttendanceDurationFormat.compact(minutes: 0), "0:00")
        XCTAssertEqual(AttendanceDurationFormat.compact(minutes: 7), "0:07")
        XCTAssertEqual(AttendanceDurationFormat.compact(minutes: 178), "2:58")
        XCTAssertEqual(AttendanceDurationFormat.compact(minutes: 538), "8:58")
    }
}
