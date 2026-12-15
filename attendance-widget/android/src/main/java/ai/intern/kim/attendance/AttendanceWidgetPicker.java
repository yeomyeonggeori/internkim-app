package ai.intern.kim.attendance;

import android.content.Context;
import android.view.View;
import android.widget.RemoteViews;
import java.util.List;

final class AttendanceWidgetPicker {

    private static final int pickerColumnsAtMost = 3;
    private static final int[] pickerButtons = {
        R.id.attendance_widget_pick_0,
        R.id.attendance_widget_pick_1,
        R.id.attendance_widget_pick_2,
        R.id.attendance_widget_pick_3,
        R.id.attendance_widget_pick_4,
        R.id.attendance_widget_pick_5,
    };
    private static final int[] pickerMarkers = {
        R.id.attendance_widget_pick_0_marker,
        R.id.attendance_widget_pick_1_marker,
        R.id.attendance_widget_pick_2_marker,
        R.id.attendance_widget_pick_3_marker,
        R.id.attendance_widget_pick_4_marker,
        R.id.attendance_widget_pick_5_marker,
    };
    private static final int[] pickerLabels = {
        R.id.attendance_widget_pick_0_label,
        R.id.attendance_widget_pick_1_label,
        R.id.attendance_widget_pick_2_label,
        R.id.attendance_widget_pick_3_label,
        R.id.attendance_widget_pick_4_label,
        R.id.attendance_widget_pick_5_label,
    };

    private AttendanceWidgetPicker() {}

    static void draw(
        Context context,
        RemoteViews views,
        AttendanceWidgetPalette palette,
        List<WorkLocation> locations,
        boolean isMoving,
        boolean isTall
    ) {
        views.setTextViewText(
            R.id.attendance_widget_picker_title,
            context.getString(isMoving ? R.string.attendance_widget_where_to_move : R.string.attendance_widget_where)
        );
        views.setOnClickPendingIntent(
            R.id.attendance_widget_back,
            AttendanceWidgetActions.action(context, AttendanceWidgetProvider.actionHideLocations, null)
        );
        int offered = Math.min(locations.size(), isTall ? pickerButtons.length : pickerColumnsAtMost);
        int perRow = isTall ? pickerColumns(offered) : Math.max(1, offered);
        for (int slot = 0; slot < pickerButtons.length; slot++) {
            int button = pickerButtons[slot];
            int column = slot % pickerColumnsAtMost;
            int index = (slot / pickerColumnsAtMost) * perRow + column;
            if (column >= perRow) {
                views.setViewVisibility(button, View.GONE);
            } else if (index >= offered) {
                views.setViewVisibility(button, View.INVISIBLE);
            } else {
                WorkLocation location = locations.get(index);
                views.setViewVisibility(button, View.VISIBLE);
                views.setTextViewText(pickerLabels[slot], location.name);
                palette.tintMarker(views, pickerMarkers[slot], location.name);
                views.setOnClickPendingIntent(
                    button,
                    AttendanceWidgetActions.action(context, AttendanceWidgetProvider.actionClockIn, location.name)
                );
            }
        }
        views.setViewVisibility(R.id.attendance_widget_pick_row_1, offered > perRow ? View.VISIBLE : View.GONE);
    }

    private static int pickerColumns(int offered) {
        if (offered <= 2) return Math.max(1, offered);
        return offered <= 4 ? 2 : pickerColumnsAtMost;
    }
}
