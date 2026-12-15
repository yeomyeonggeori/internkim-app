import Foundation

enum AttendanceDefaultWorkplace: Equatable {
    case none
    case chosen(WorkLocation)

    static func of(configured: String?, among locations: [WorkLocation]) -> AttendanceDefaultWorkplace {
        if let registered = locations.first(where: { $0.name == configured }) {
            return .chosen(registered)
        }
        guard let first = locations.first else { return .none }
        return .chosen(first)
    }

    static func others(besides chosen: WorkLocation?, among locations: [WorkLocation]) -> [WorkLocation] {
        guard let chosen else { return locations }
        return locations.filter { $0.name != chosen.name }
    }

    var location: WorkLocation? {
        guard case let .chosen(location) = self else { return nil }
        return location
    }
}
