package ai.intern.kim.attendance;

import android.content.Context;
import android.util.Log;
import androidx.annotation.Nullable;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.TimeZone;

final class AttendanceWidgetReader {

    private static final String logTag = "AttendanceWidget";

    private AttendanceWidgetReader() {}

    static AttendanceWidgetEntry read(Context context, long now, boolean isTick) {
        try {
            AttendanceAPI api = AttendanceAPI.held(context);
            String origin = api.credential.origin;
            AttendanceWidgetCache cache = AttendanceWidgetCacheStore.held(context, origin);
            if (isTick && AttendanceWidgetCache.drawsTickFromCache(cache.rowsListedAt, cache.settings, now)) {
                return fromHeld(cache, now);
            }
            boolean drawsTap = AttendanceWidgetCache.drawsTapFromCache(cache.tappedAt, now);
            boolean isStale = false;
            TimeZone zone = TimeZone.getDefault();

            CompanySettings settings;
            if (cache.settings != null && AttendanceWidgetCache.settingsAreFresh(cache.settingsFetchedAt, now)) {
                settings = cache.settings;
            } else if (cache.settings != null && drawsTap) {
                settings = cache.settings;
                isStale = true;
            } else {
                CompanySettings fetched = api.settings();
                AttendanceWidgetCacheStore.amend(context, origin, held -> {
                    held.settings = fetched;
                    held.settingsFetchedAt = now;
                });
                settings = fetched;
            }

            List<AttendanceRow> rows = AttendanceWidgetCache.rowsShown(
                cache.rows,
                cache.pending,
                cache.rowsTrustedUntil,
                drawsTap && cache.rowsListedAt != null,
                now
            );
            String personName = cache.personName;
            ActiveLeave leave = cache.leave;
            String latestClockInAt = cache.latestClockInAt;
            if (rows != null) {
                isStale = isStale || cache.rowsTrustedUntil == null || now >= cache.rowsTrustedUntil;
            } else {
                AttendanceListing listed = api.sinceYesterday(now, zone);
                AttendanceAPI.CurrentState answered = currentState(api, cache.leave, cache.latestClockInAt);
                AttendanceWidgetCacheStore.amend(context, origin, held -> {
                    held.rows = listed.rows;
                    held.rowsListedAt = now;
                    held.personName = listed.personName;
                    held.leave = answered.leave;
                    held.latestClockInAt = answered.latestClockInAt;
                });
                rows = listed.rows;
                personName = listed.personName;
                leave = answered.leave;
                latestClockInAt = answered.latestClockInAt;
            }

            AttendanceToday today = AttendanceToday.of(rows, now, zone);
            return new AttendanceWidgetEntry(now, today, settings.workLocations, zone, null, isStale, leave, personName, latestClockInAt);
        } catch (AttendanceAPI.Failure failure) {
            return AttendanceWidgetEntry.failed(now, failure.getMessage(), failure.getCause() instanceof IOException);
        }
    }

    private static AttendanceAPI.CurrentState currentState(
        AttendanceAPI api,
        @Nullable ActiveLeave heldLeave,
        @Nullable String heldLatestClockInAt
    ) {
        try {
            return api.currentState();
        } catch (AttendanceAPI.Failure failure) {
            Log.w(logTag, "the current attendance state could not be read, so the widget keeps the last one it knew", failure);
            return new AttendanceAPI.CurrentState(heldLeave, heldLatestClockInAt);
        }
    }

    private static AttendanceWidgetEntry fromHeld(AttendanceWidgetCache cache, long now) {
        CompanySettings settings = cache.settings;
        TimeZone zone = TimeZone.getDefault();
        List<AttendanceRow> rows = new ArrayList<>(cache.rows);
        if (cache.pending != null) rows.add(cache.pending);
        AttendanceToday today = AttendanceToday.of(rows, now, zone);
        return new AttendanceWidgetEntry(now, today, settings.workLocations, zone, null, false, cache.leave, cache.personName, cache.latestClockInAt);
    }
}
