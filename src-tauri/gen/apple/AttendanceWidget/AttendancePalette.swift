import SwiftUI

struct AttendancePalette {
    private static let chipLocationShare = 0.55
    private static let surfaceTintShare = 0.12
    private static let trackTintOpacity = 0.18
    private static let leaveOpacity = 0.3

    let surfaceRGB: AttendanceRGB
    let foregroundRGB: AttendanceRGB
    let borderRGB: AttendanceRGB
    let muted: Color
    let mutedForeground: Color
    let primary: Color
    let primaryForeground: Color
    let destructive: Color

    var surface: Color { Color(surfaceRGB) }
    var foreground: Color { Color(foregroundRGB) }
    var border: Color { Color(borderRGB) }
    var leave: Color { destructive.opacity(Self.leaveOpacity) }

    static let light = AttendancePalette(
        surfaceRGB: AttendanceRGB(red: 255, green: 255, blue: 255),
        foregroundRGB: AttendanceRGB(red: 9, green: 9, blue: 11),
        borderRGB: AttendanceRGB(red: 228, green: 228, blue: 231),
        muted: Color(AttendanceRGB(red: 244, green: 244, blue: 245)),
        mutedForeground: Color(AttendanceRGB(red: 113, green: 113, blue: 122)),
        primary: Color(AttendanceRGB(red: 24, green: 24, blue: 27)),
        primaryForeground: Color(AttendanceRGB(red: 250, green: 250, blue: 250)),
        destructive: Color(AttendanceRGB(red: 220, green: 38, blue: 38))
    )

    static let dark = AttendancePalette(
        surfaceRGB: AttendanceRGB(red: 9, green: 9, blue: 11),
        foregroundRGB: AttendanceRGB(red: 250, green: 250, blue: 250),
        borderRGB: AttendanceRGB(red: 59, green: 59, blue: 65),
        muted: Color(AttendanceRGB(red: 39, green: 39, blue: 42)),
        mutedForeground: Color(AttendanceRGB(red: 161, green: 161, blue: 170)),
        primary: Color(AttendanceRGB(red: 228, green: 228, blue: 231)),
        primaryForeground: Color(AttendanceRGB(red: 24, green: 24, blue: 27)),
        destructive: Color(AttendanceRGB(red: 248, green: 113, blue: 113))
    )

    static func of(_ scheme: ColorScheme) -> AttendancePalette {
        scheme == .dark ? dark : light
    }

    func chipBorder(for location: AttendanceRGB?) -> Color {
        guard let location else { return border }
        return Color(location.mixed(Self.chipLocationShare, into: borderRGB))
    }

    func chipText(for location: AttendanceRGB?) -> Color {
        guard let location else { return foreground }
        return Color(location.mixed(Self.chipLocationShare, into: foregroundRGB))
    }

    func locationColor(_ location: WorkLocation?) -> Color {
        guard let rgb = AttendanceRGB(hex: location?.color) else { return mutedForeground }
        return Color(rgb)
    }

    static func tintedSurface(for location: AttendanceRGB) -> Color {
        Color(location.mixed(surfaceTintShare, into: .white))
    }

    static func tintedTrack(for location: AttendanceRGB) -> Color {
        Color(location).opacity(trackTintOpacity)
    }
}

extension Color {
    init(_ rgb: AttendanceRGB) {
        self.init(red: rgb.red / 255, green: rgb.green / 255, blue: rgb.blue / 255)
    }
}
