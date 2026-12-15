import Foundation

enum AttendanceDurationFormat {
    static func compact(minutes: Int) -> String {
        let whole = max(0, minutes)
        return String(format: "%d:%02d", whole / 60, whole % 60)
    }
}
