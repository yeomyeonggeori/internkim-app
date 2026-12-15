import SwiftUI

struct AttendanceLook {
    let palette: AttendancePalette
    let surface: Color
    let track: Color

    static func of(_ entry: AttendanceEntry, scheme: ColorScheme, isFullColor: Bool) -> AttendanceLook {
        let palette = AttendancePalette.of(scheme)
        let plain = AttendanceLook(palette: palette, surface: palette.surface, track: palette.muted)
        guard scheme == .light, isFullColor, entry.today.isWorking else { return plain }
        guard let rgb = AttendanceRGB(hex: entry.location(named: entry.today.location)?.color) else { return plain }
        return AttendanceLook(
            palette: palette,
            surface: AttendancePalette.tintedSurface(for: rgb),
            track: AttendancePalette.tintedTrack(for: rgb)
        )
    }
}
