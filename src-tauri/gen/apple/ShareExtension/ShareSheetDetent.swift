import CoreGraphics

enum ShareSheetDetent: Equatable {
    case resting
    case expanded
}

struct ShareSheetHeights: Equatable {
    let resting: CGFloat
    let expanded: CGFloat

    static let rowsAlwaysShown: CGFloat = 3
    static let rowsShownAtRest: CGFloat = 5
    static let sectionTitlesShownAtRest: CGFloat = 2
    static let gapAbove: CGFloat = 8

    static func measure(
        available: CGFloat,
        chrome: CGFloat,
        list: CGFloat,
        row: CGFloat,
        sectionTitle: CGFloat
    ) -> ShareSheetHeights {
        let expanded = max(available - gapAbove, 0)
        let fewest = chrome + row * rowsAlwaysShown
        let most = chrome + row * rowsShownAtRest + sectionTitle * sectionTitlesShownAtRest
        let resting = min(expanded, max(fewest, min(most, chrome + list)))
        return ShareSheetHeights(resting: resting, expanded: expanded)
    }

    func height(of detent: ShareSheetDetent) -> CGFloat {
        detent == .resting ? resting : expanded
    }
}

enum ShareSheetDrag {
    static let settle: CGFloat = 80
    static let dismissDistance: CGFloat = 110
    static let dismissFling: CGFloat = 240

    enum Outcome: Equatable {
        case stay
        case move(ShareSheetDetent)
        case dismiss
    }

    static func outcome(from detent: ShareSheetDetent, moved: CGFloat, predicted: CGFloat) -> Outcome {
        switch detent {
        case .resting:
            if predicted < -settle { return .move(.expanded) }
            if moved > dismissDistance || predicted > dismissFling { return .dismiss }
            return .stay
        case .expanded:
            if predicted > settle { return .move(.resting) }
            return .stay
        }
    }
}
