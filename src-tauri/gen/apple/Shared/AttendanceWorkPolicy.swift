import Foundation

struct AttendanceWorkPolicyRevision: Decodable {
    let effectiveDate: String
    let workMode: String
    let workingWeekdays: [Int]
    let dailyTargetMinutes: Int
}

struct AttendanceWorkPolicyRecord: Decodable {
    let revisions: [AttendanceWorkPolicyRevision]
}

struct AttendanceWorkPolicy: Decodable {
    let policy: AttendanceWorkPolicyRecord?
}

struct AttendanceWeeklyTarget: Codable, Equatable {
    private static let autonomousMode = "autonomous"
    private static let scaleOverTarget = 1.25

    let dailyTargetMinutes: Int
    let workingWeekdays: [Int]

    var targetMinutes: Int {
        dailyTargetMinutes * workingWeekdays.count
    }

    var scaleMinutes: Int {
        Int((Double(targetMinutes) * Self.scaleOverTarget).rounded(.up))
    }

    static func of(_ answer: AttendanceWorkPolicy, on day: String) -> AttendanceWeeklyTarget? {
        guard let revision = inForce(answer.policy?.revisions ?? [], on: day) else { return nil }
        guard revision.workMode != autonomousMode else { return nil }
        guard revision.dailyTargetMinutes > 0, !revision.workingWeekdays.isEmpty else { return nil }
        return AttendanceWeeklyTarget(
            dailyTargetMinutes: revision.dailyTargetMinutes,
            workingWeekdays: revision.workingWeekdays
        )
    }

    private static func inForce(_ revisions: [AttendanceWorkPolicyRevision], on day: String) -> AttendanceWorkPolicyRevision? {
        let ordered = revisions.sorted { $0.effectiveDate < $1.effectiveDate }
        return ordered.last { $0.effectiveDate <= day } ?? ordered.first
    }
}
