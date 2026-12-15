import XCTest

final class AttendanceColorMixTests: XCTestCase {
    private let homeGreen = AttendanceRGB(hex: "#10B981")!
    private let officeBlue = AttendanceRGB(hex: "#3B82F6")!

    func testTheWorkingSurfaceMixesTwelvePercentOfTheLocationIntoWhite() {
        XCTAssertEqual(homeGreen.mixed(0.12, into: .white), AttendanceRGB(hex: "#E2F7F0"))
        XCTAssertEqual(officeBlue.mixed(0.12, into: .white), AttendanceRGB(hex: "#E7F0FE"))
    }

    func testTheLocationChipMixesTheLocationIntoTheBorderAndForeground() {
        XCTAssertEqual(homeGreen.mixed(0.55, into: AttendanceRGB(hex: "#E4E4E7")!), AttendanceRGB(hex: "#6FCCAF"))
        XCTAssertEqual(homeGreen.mixed(0.55, into: AttendanceRGB(hex: "#09090B")!), AttendanceRGB(hex: "#0D6A4C"))
        XCTAssertEqual(homeGreen.mixed(0.55, into: AttendanceRGB(hex: "#3B3B41")!), AttendanceRGB(hex: "#238064"))
        XCTAssertEqual(homeGreen.mixed(0.55, into: AttendanceRGB(hex: "#FAFAFA")!), AttendanceRGB(hex: "#79D6B7"))
    }

    func testAColourThatIsNotSixHexDigitsIsNoColour() {
        XCTAssertNil(AttendanceRGB(hex: nil))
        XCTAssertNil(AttendanceRGB(hex: "#FFF"))
        XCTAssertNil(AttendanceRGB(hex: "blue"))
    }
}
