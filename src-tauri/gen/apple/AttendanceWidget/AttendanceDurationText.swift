import SwiftUI

struct AttendanceDurationText: View {
    private static let quietOpacity = 0.4
    private static let unitOpacity = 0.6
    private static let unitScale = 0.8
    private static let groupGap = 0.35
    private static let smallestScale = 0.6

    let minutes: Int
    let size: CGFloat
    let color: Color
    var weight: Font.Weight = .semibold

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: size * Self.groupGap) {
            group(String(format: "%02d", minutes / 60), unit: "h")
            group(String(format: "%02d", minutes % 60), unit: "m")
        }
        .lineLimit(1)
        .minimumScaleFactor(Self.smallestScale)
    }

    private func group(_ digits: String, unit: LocalizedStringKey) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 1) {
            number(digits)
            Text(unit)
                .font(.system(size: size * Self.unitScale, weight: .regular))
                .foregroundColor(color.opacity(Self.unitOpacity))
        }
    }

    private func number(_ digits: String) -> Text {
        let font = Font.system(size: size, weight: weight, design: .monospaced).monospacedDigit()
        guard digits.hasPrefix("0") else { return Text(digits).font(font).foregroundColor(color) }
        guard digits != "00" else { return Text(digits).font(font).foregroundColor(quiet) }
        return Text("0").font(font).foregroundColor(quiet)
            + Text(String(digits.dropFirst())).font(font).foregroundColor(color)
    }

    private var quiet: Color {
        color.opacity(Self.quietOpacity)
    }
}
