import Foundation

enum AttendanceLeaveAndTargetReader {
    static func activeLeave(api: AttendanceAPI, keeping cached: AttendanceActiveLeave?) async -> AttendanceActiveLeave? {
        do {
            return try await api.current().activeLeave
        } catch {
            return cached
        }
    }

    static func weeklyTarget(
        api: AttendanceAPI,
        cache: AttendanceWidgetCache,
        drawsTap: Bool,
        now: Date,
        in timeZone: TimeZone
    ) async -> AttendanceWeeklyTarget? {
        if AttendanceWidgetCache.settingsAreFresh(fetchedAt: cache.workPolicyFetchedAt, now: now) || drawsTap {
            return cache.weeklyTarget
        }
        do {
            let answer = try await api.workPolicy()
            let target = AttendanceWeeklyTarget.of(answer, on: CompanyClock.day(of: now, in: timeZone))
            AttendanceWidgetCache.amend(origin: cache.origin) {
                $0.weeklyTarget = target
                $0.workPolicyFetchedAt = now
            }
            return target
        } catch {
            return nil
        }
    }
}
