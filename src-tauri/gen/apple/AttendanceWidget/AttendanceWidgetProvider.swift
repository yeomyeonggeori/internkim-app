import WidgetKit

struct AttendanceProvider: AppIntentTimelineProvider {
    private static let minutesDrawnAhead = 4 * 60
    private static let retryAfterFailure: TimeInterval = 30 * 60

    func placeholder(in context: Context) -> AttendanceEntry {
        AttendanceEntry.nothingYet()
    }

    func snapshot(for configuration: AttendanceWidgetConfiguration, in context: Context) async -> AttendanceEntry {
        await read(at: Date(), chosen: configuration.workplace?.name).entry
    }

    func timeline(
        for configuration: AttendanceWidgetConfiguration,
        in context: Context
    ) async -> Timeline<AttendanceEntry> {
        let now = Date()
        let drawn = await read(at: now, chosen: configuration.workplace?.name)
        let (entries, refreshAt) = entries(of: drawn.entry, at: now)
        let redrawAt = drawn.isStale ? min(refreshAt, now.addingTimeInterval(AttendanceWidgetCache.tapRedrawnAfter)) : refreshAt
        return Timeline(entries: entries, policy: .after(redrawAt))
    }

    private func entries(of read: AttendanceEntry, at now: Date) -> ([AttendanceEntry], Date) {
        let (drawn, refreshAt) = dayEntries(of: read, at: now)
        guard let closing = AttendanceLocationChoice.closes(after: now) else {
            return (drawn, refreshAt)
        }
        let leaveChanges = leaveMoments(of: read, after: now, before: closing).map { read.at($0) }
        let afterClosing = drawn.filter { $0.date > closing }
        return ([read.at(now, isChoosingLocation: true)] + leaveChanges + [read.at(closing)] + afterClosing, refreshAt)
    }

    private func leaveMoments(of read: AttendanceEntry, after now: Date, before limit: Date) -> [Date] {
        guard !read.today.isWorking, let leave = read.activeLeave else { return [] }
        return leave.boundaries(after: now, before: limit)
    }

    private func dayEntries(of read: AttendanceEntry, at now: Date) -> ([AttendanceEntry], Date) {
        let minutesLeftToday = AttendanceToday.minutesLeftInDay(after: read.currentTime)
        let idleUntil = read.failure == nil
            ? now.addingTimeInterval(TimeInterval(minutesLeftToday * 60))
            : now.addingTimeInterval(Self.retryAfterFailure)

        var entries: [AttendanceEntry] = []
        if let refusal = AttendanceRefusal.recent(at: now) {
            entries.append(read.at(now, refusal: refusal))
            entries.append(read.at(now.addingTimeInterval(AttendanceRefusal.shownFor)))
        } else {
            entries.append(read.at(now))
        }

        guard read.today.isWorking else {
            let leaveChanges = leaveMoments(of: read, after: now, before: idleUntil).map { read.at($0) }
            return ((entries + leaveChanges).sorted { $0.date < $1.date }, idleUntil)
        }
        let minutesAhead = min(Self.minutesDrawnAhead, minutesLeftToday)
        for minute in stride(from: 1, to: minutesAhead, by: 1) {
            entries.append(read.at(now.addingTimeInterval(TimeInterval(minute * 60))))
        }
        return (entries, now.addingTimeInterval(TimeInterval(minutesAhead * 60)))
    }

    private func read(at now: Date, chosen: String?) async -> (entry: AttendanceEntry, isStale: Bool) {
        do {
            let api = try AttendanceAPI.held()
            let origin = api.credential.origin
            let cache = AttendanceWidgetCache.held(origin: origin)
            let drawsTap = AttendanceWidgetCache.drawsTapFromCache(tappedAt: cache.tappedAt, now: now)
            var isStale = false

            let settings: CompanySettings
            if let cached = cache.settings, AttendanceWidgetCache.settingsAreFresh(fetchedAt: cache.settingsFetchedAt, now: now) {
                settings = cached
            } else if let cached = cache.settings, drawsTap {
                settings = cached
                isStale = true
            } else {
                let fetched = try await api.settings()
                AttendanceWidgetCache.amend(origin: origin) {
                    $0.settings = fetched
                    $0.settingsFetchedAt = now
                }
                settings = fetched
            }
            let zone = TimeZone.current

            let rows: [AttendanceRow]
            if !AttendanceWidgetStore.serverChanged(since: cache.tappedAt), let shown = AttendanceWidgetCache.rowsShown(
                cachedRows: cache.rows,
                pending: cache.pending,
                rowsTrustedUntil: cache.rowsTrustedUntil,
                drawsTap: drawsTap && cache.rowsListedAt != nil,
                now: now
            ) {
                rows = shown
                isStale = isStale || cache.rowsTrustedUntil.map { now >= $0 } ?? true
            } else {
                async let currentRead = AttendanceLeaveAndTargetReader.currentState(
                    api: api,
                    keepingLeave: cache.activeLeave,
                    keepingLatestClockIn: cache.latestClockInAt
                )
                let listed = try await api.listed(
                    from: AttendanceWeek.listedFrom(now: now, in: zone),
                    to: CompanyClock.day(of: now, in: zone)
                )
                let current = await currentRead
                AttendanceWidgetCache.amend(origin: origin) {
                    $0.rows = listed.attendance
                    $0.rowsListedAt = now
                    $0.personName = listed.personName
                    $0.activeLeave = current.activeLeave
                    $0.latestClockInAt = current.latestClockInAt
                }
                rows = listed.attendance
            }
            let weeklyTarget = await AttendanceLeaveAndTargetReader.weeklyTarget(
                api: api,
                cache: cache,
                drawsTap: drawsTap,
                now: now,
                in: zone
            )
            let refreshed = AttendanceWidgetCache.held(origin: origin)

            let entry = AttendanceEntry(
                date: now,
                today: AttendanceToday.of(rows: rows, now: now, in: zone),
                locations: settings.workLocations,
                configuredWorkplace: chosen,
                timeZone: zone,
                failure: nil,
                personName: refreshed.personName,
                activeLeave: refreshed.activeLeave,
                latestClockInAt: refreshed.latestClockInAt,
                weekEarlierMinutes: AttendanceWeek.earlierDaysMinutes(rows: rows, now: now, in: zone),
                weeklyTarget: weeklyTarget
            )
            return (entry, isStale)
        } catch {
            let entry = AttendanceEntry(
                date: now,
                today: AttendanceToday(),
                locations: [],
                configuredWorkplace: chosen,
                timeZone: .current,
                failure: error.localizedDescription
            )
            return (entry, false)
        }
    }
}
