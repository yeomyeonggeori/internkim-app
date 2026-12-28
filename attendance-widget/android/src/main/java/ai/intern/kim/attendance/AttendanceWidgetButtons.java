package ai.intern.kim.attendance;

import android.app.PendingIntent;
import android.content.Context;
import android.view.View;
import android.widget.RemoteViews;
import androidx.annotation.Nullable;
import java.util.List;

final class AttendanceWidgetButtons {

    private AttendanceWidgetButtons() {}

    static void draw(
        Context context,
        RemoteViews views,
        AttendanceWidgetEntry entry,
        AttendanceWidgetPalette palette,
        AttendanceWidgetPhase phase,
        AttendanceDefaultWorkplace choice,
        List<WorkLocation> offered,
        boolean offersSecondary
    ) {
        boolean showsSecondary = offersSecondary && !offered.isEmpty();
        views.setViewVisibility(R.id.attendance_widget_secondary, View.GONE);
        drawPrimary(views, context.getString(R.string.attendance_widget_clock_in), true);

        if (phase == AttendanceWidgetPhase.working) {
            drawPrimary(views, context.getString(R.string.attendance_widget_clock_out), true);
            views.setOnClickPendingIntent(R.id.attendance_widget_primary, broadcast(context, AttendanceWidgetProvider.actionClockOut, null));
            if (showsSecondary) drawMove(context, views);
            return;
        }
        if (phase == AttendanceWidgetPhase.onLeave || entry.hasUnclosedEarlierClockIn()) {
            views.setOnClickPendingIntent(R.id.attendance_widget_primary, AttendanceWidgetActions.openApp(context));
            return;
        }
        if (entry.locations.isEmpty()) {
            drawPrimary(views, context.getString(R.string.attendance_widget_clock_in), false);
            return;
        }
        String location = choice.location == null ? null : choice.location.name;
        views.setOnClickPendingIntent(R.id.attendance_widget_primary, broadcast(context, AttendanceWidgetProvider.actionClockIn, location));
        if (showsSecondary && choice.location != null) {
            drawSelector(views, palette, choice.location, broadcast(context, AttendanceWidgetProvider.actionShowLocations, null));
        }
    }

    private static void drawPrimary(RemoteViews views, String label, boolean isEnabled) {
        int shown = isEnabled ? R.id.attendance_widget_primary : R.id.attendance_widget_primary_disabled;
        views.setViewVisibility(R.id.attendance_widget_primary, isEnabled ? View.VISIBLE : View.GONE);
        views.setViewVisibility(R.id.attendance_widget_primary_disabled, isEnabled ? View.GONE : View.VISIBLE);
        views.setTextViewText(shown, label);
    }

    private static void drawMove(Context context, RemoteViews views) {
        drawSecondary(views, context.getString(R.string.attendance_widget_move_location), false);
        views.setOnClickPendingIntent(R.id.attendance_widget_secondary, broadcast(context, AttendanceWidgetProvider.actionShowLocations, null));
    }

    private static void drawSelector(RemoteViews views, AttendanceWidgetPalette palette, WorkLocation location, PendingIntent opens) {
        drawSecondary(views, location.name, true);
        views.setViewVisibility(R.id.attendance_widget_secondary_marker, View.VISIBLE);
        palette.tintMarker(views, R.id.attendance_widget_secondary_marker, location.name);
        views.setOnClickPendingIntent(R.id.attendance_widget_secondary, opens);
    }

    private static void drawSecondary(RemoteViews views, String label, boolean showsChevron) {
        views.setViewVisibility(R.id.attendance_widget_secondary, View.VISIBLE);
        views.setViewVisibility(R.id.attendance_widget_secondary_marker, View.GONE);
        views.setViewVisibility(R.id.attendance_widget_secondary_chevron, showsChevron ? View.VISIBLE : View.GONE);
        views.setTextViewText(R.id.attendance_widget_secondary_label, label);
    }

    private static PendingIntent broadcast(Context context, String action, @Nullable String location) {
        return AttendanceWidgetActions.action(context, action, location);
    }
}
