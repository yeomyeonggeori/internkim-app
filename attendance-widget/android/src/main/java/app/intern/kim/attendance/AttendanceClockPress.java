package app.intern.kim.attendance;

import android.content.Context;
import androidx.annotation.Nullable;

final class AttendanceClockPress {

    private AttendanceClockPress() {}

    static void press(Context context, String kind, @Nullable String location) {
        AttendanceLocationChoice.close(context);

        AttendanceAPI api;
        try {
            api = AttendanceAPI.held(context);
        } catch (AttendanceAPI.Failure noKey) {
            AttendanceRefusal.keep(context, noKey.getMessage(), System.currentTimeMillis());
            AttendanceWidgetHaptic.failure(context);
            AttendanceWidgetRefresh.redrawNow(context, false);
            return;
        }

        String origin = api.credential.origin;
        long tapped = System.currentTimeMillis();
        AttendanceRow optimistic = AttendanceWidgetCache.optimisticRow(kind, location, tapped);

        AttendanceWidgetCacheStore.amend(context, origin, cache -> {
            cache.pending = optimistic;
            cache.tappedAt = tapped;
            cache.rowsTrustedUntil = tapped + AttendanceWidgetCache.rowsTrustedFor;
        });
        AttendanceWidgetRefresh.redrawNow(context, false);

        save(context, api, kind, location, optimistic);
    }

    private static void save(
        Context context,
        AttendanceAPI api,
        String kind,
        @Nullable String location,
        AttendanceRow pressed
    ) {
        String origin = api.credential.origin;
        try {
            AttendanceWrite written = api.clock(kind, location);
            AttendanceRow added = written.event == null ? null : AttendanceWidgetCache.row(written.event);
            AttendanceWidgetCacheStore.amend(context, origin, cache ->
                cache.settle(pressed, written, added, System.currentTimeMillis())
            );
            AttendanceWidgetHaptic.success(context);
        } catch (AttendanceAPI.Failure refused) {
            AttendanceWidgetCacheStore.amend(context, origin, cache -> cache.refuse(pressed));
            AttendanceRefusal.keep(context, refused.getMessage(), System.currentTimeMillis());
            AttendanceWidgetHaptic.failure(context);
        }
        AttendanceWidgetRefresh.redrawNow(context, false);
    }
}
