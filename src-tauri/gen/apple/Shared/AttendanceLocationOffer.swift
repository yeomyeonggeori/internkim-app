import Foundation

enum AttendanceLocationOffer {
    static func offered(
        for today: AttendanceToday,
        defaultLocation: WorkLocation?,
        among locations: [WorkLocation]
    ) -> [WorkLocation] {
        guard today.isWorking else {
            return AttendanceDefaultWorkplace.others(besides: defaultLocation, among: locations)
        }
        return locations.filter { $0.name != today.location }
    }
}
