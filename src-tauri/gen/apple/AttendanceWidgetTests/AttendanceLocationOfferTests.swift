import XCTest

final class AttendanceLocationOfferTests: XCTestCase {
    private let office = WorkLocation(name: "본사", color: "#3B82F6")
    private let home = WorkLocation(name: "재택", color: "#10B981")
    private let field = WorkLocation(name: "외근", color: "#F59E0B")
    private let clockedIn = Date(timeIntervalSince1970: 1_789_600_000)

    private func working(at location: String?) -> AttendanceToday {
        AttendanceToday(segments: [
            AttendanceSegment(
                location: location,
                startTime: "09:02",
                endTime: nil,
                workedMinutes: 0,
                isOpen: true,
                clockInTime: "09:02",
                clockInAt: clockedIn,
                clockOutTime: nil
            )
        ])
    }

    func testWhileWorkingThePickerNeverOffersTheCurrentLocation() {
        let offered = AttendanceLocationOffer.offered(for: working(at: "재택"), defaultLocation: office, among: [office, home, field])
        XCTAssertEqual(offered, [office, field])
    }

    func testWhileWorkingWithoutALocationEveryLocationIsOffered() {
        let offered = AttendanceLocationOffer.offered(for: working(at: nil), defaultLocation: office, among: [office, home])
        XCTAssertEqual(offered, [office, home])
    }

    func testBeforeClockingInThePickerOffersTheOthersBesidesTheDefault() {
        let offered = AttendanceLocationOffer.offered(for: AttendanceToday(), defaultLocation: office, among: [office, home, field])
        XCTAssertEqual(offered, [home, field])
    }
}
