import Foundation

struct AttendanceRGB: Equatable {
    static let white = AttendanceRGB(red: 255, green: 255, blue: 255)

    let red: Double
    let green: Double
    let blue: Double

    init(red: Double, green: Double, blue: Double) {
        self.red = red
        self.green = green
        self.blue = blue
    }

    init?(hex: String?) {
        guard let hex else { return nil }
        let digits = hex.hasPrefix("#") ? String(hex.dropFirst()) : hex
        guard digits.count == 6, let value = UInt32(digits, radix: 16) else { return nil }
        self.init(
            red: Double((value >> 16) & 0xFF),
            green: Double((value >> 8) & 0xFF),
            blue: Double(value & 0xFF)
        )
    }

    func mixed(_ share: Double, into base: AttendanceRGB) -> AttendanceRGB {
        AttendanceRGB(
            red: (red * share + base.red * (1 - share)).rounded(),
            green: (green * share + base.green * (1 - share)).rounded(),
            blue: (blue * share + base.blue * (1 - share)).rounded()
        )
    }
}
