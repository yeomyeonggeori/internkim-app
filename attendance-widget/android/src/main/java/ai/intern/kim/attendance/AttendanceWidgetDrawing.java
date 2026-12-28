package ai.intern.kim.attendance;

import android.content.Context;
import android.view.View;
import android.widget.RemoteViews;
import androidx.annotation.Nullable;
import java.util.List;

final class AttendanceWidgetDrawing {

    private AttendanceWidgetDrawing() {}

    static RemoteViews views(
        Context context,
        AttendanceWidgetEntry entry,
        int widgetID,
        AttendanceWidgetSize size,
        @Nullable String refusal,
        boolean isChoosingLocation
    ) {
        RemoteViews views = new RemoteViews(context.getPackageName(), size.layout());
        views.setOnClickPendingIntent(R.id.attendance_widget_root, AttendanceWidgetActions.openApp(context));
        AttendanceWidgetPalette palette = AttendanceWidgetPalette.of(context, entry);
        palette.tintSurface(views, R.id.attendance_widget_surface);

        if (entry.failure != null) {
            views.setViewVisibility(R.id.attendance_widget_failure, View.VISIBLE);
            views.setViewVisibility(R.id.attendance_widget_today, View.GONE);
            views.setViewVisibility(R.id.attendance_widget_picker, View.GONE);
            views.setTextViewText(R.id.attendance_widget_failure, entry.failure);
            return views;
        }
        views.setViewVisibility(R.id.attendance_widget_failure, View.GONE);

        AttendanceDefaultWorkplace choice = AttendanceDefaultWorkplace.of(
            AttendanceWidgetStore.workplace(context, widgetID),
            entry.locations
        );
        List<WorkLocation> offered = AttendancePickerLocations.offered(entry.today, choice, entry.locations);
        AttendanceWidgetPhase phase = AttendanceWidgetPhase.of(entry);

        if (size.isMedium() && isChoosingLocation && phase != AttendanceWidgetPhase.onLeave && !entry.hasUnclosedEarlierClockIn() && !offered.isEmpty()) {
            views.setViewVisibility(R.id.attendance_widget_today, View.GONE);
            views.setViewVisibility(R.id.attendance_widget_picker, View.VISIBLE);
            AttendanceWidgetPicker.draw(context, views, palette, offered, entry.today.isWorking(), size.isTall());
            return views;
        }
        views.setViewVisibility(R.id.attendance_widget_today, View.VISIBLE);
        views.setViewVisibility(R.id.attendance_widget_picker, View.GONE);

        AttendanceWidgetSummary.Message message = AttendanceWidgetSummary.message(context, entry, phase, refusal);
        AttendanceWidgetSummary.draw(context, views, entry, palette, phase, message, size);
        if (size.rowsShown() > 0) {
            int rowsShown = message != null && size.isLarge() ? size.rowsShown() - 1 : size.rowsShown();
            AttendanceShiftRows.draw(context, views, entry, palette, phase, rowsShown);
        }
        AttendanceWidgetButtons.draw(context, views, entry, palette, phase, choice, offered, size.isMedium());
        return views;
    }
}
