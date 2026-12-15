import SwiftUI

struct AttendanceBarPiece {
    let color: Color
    let widthPercent: Double
}

struct AttendanceTrack: View {
    let pieces: [AttendanceBarPiece]
    let track: Color

    var body: some View {
        GeometryReader { area in
            ZStack(alignment: .leading) {
                Rectangle().fill(track)
                HStack(spacing: 0) {
                    ForEach(Array(pieces.enumerated()), id: \.offset) { _, piece in
                        Rectangle()
                            .fill(piece.color)
                            .frame(width: area.size.width * min(1, max(0, piece.widthPercent) / 100))
                    }
                }
            }
            .clipShape(Capsule())
        }
        .frame(height: 6)
    }
}

struct AttendanceDayBar: View {
    let entry: AttendanceEntry
    let look: AttendanceLook

    var body: some View {
        AttendanceTrack(pieces: workedPieces + leavePieces, track: look.track)
    }

    private var workedPieces: [AttendanceBarPiece] {
        entry.today.bars(currentTime: entry.currentTime).map { bar in
            AttendanceBarPiece(color: look.palette.locationColor(entry.location(named: bar.location)), widthPercent: bar.widthPercent)
        }
    }

    private var leavePieces: [AttendanceBarPiece] {
        guard let span = entry.leaveSpan else { return [] }
        return [AttendanceBarPiece(color: look.palette.leave, widthPercent: span.widthPercent)]
    }
}
