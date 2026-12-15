package ai.intern.kim.attendance;

import android.content.Context;
import android.graphics.Color;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.ForegroundColorSpan;
import android.view.View;
import android.widget.RemoteViews;
import androidx.annotation.Nullable;
import java.util.ArrayList;
import java.util.List;

final class AttendanceShiftRows {

    private static final float nowAlpha = 0.7f;
    private static final int[][] slots = {
        {
            R.id.attendance_widget_row_0,
            R.id.attendance_widget_row_0_marker,
            R.id.attendance_widget_row_0_name,
            R.id.attendance_widget_row_0_times,
            R.id.attendance_widget_row_0_duration,
        },
        {
            R.id.attendance_widget_row_1,
            R.id.attendance_widget_row_1_marker,
            R.id.attendance_widget_row_1_name,
            R.id.attendance_widget_row_1_times,
            R.id.attendance_widget_row_1_duration,
        },
        {
            R.id.attendance_widget_row_2,
            R.id.attendance_widget_row_2_marker,
            R.id.attendance_widget_row_2_name,
            R.id.attendance_widget_row_2_times,
            R.id.attendance_widget_row_2_duration,
        },
    };

    private AttendanceShiftRows() {}

    static void draw(
        Context context,
        RemoteViews views,
        AttendanceWidgetEntry entry,
        AttendanceWidgetPalette palette,
        AttendanceWidgetPhase phase,
        int rowsShown
    ) {
        List<Row> rows = rows(context, entry, palette, phase);
        List<Row> shown = rows.subList(Math.max(0, rows.size() - rowsShown), rows.size());
        views.setViewVisibility(R.id.attendance_widget_rows_empty, shown.isEmpty() ? View.VISIBLE : View.GONE);
        for (int slot = 0; slot < slots.length; slot++) {
            if (slot < shown.size()) {
                drawRow(context, views, slots[slot], shown.get(slot), palette);
            } else {
                views.setViewVisibility(slots[slot][0], View.GONE);
            }
        }
    }

    private static List<Row> rows(Context context, AttendanceWidgetEntry entry, AttendanceWidgetPalette palette, AttendanceWidgetPhase phase) {
        List<Row> rows = new ArrayList<>();
        Row leave = phase == AttendanceWidgetPhase.onLeave ? leaveRow(context, entry) : null;
        for (AttendanceToday.Segment segment : entry.today.segments) rows.add(shiftRow(context, entry, palette, segment));
        if (leave != null) rows.add(leave);
        return rows;
    }

    private static Row shiftRow(Context context, AttendanceWidgetEntry entry, AttendanceWidgetPalette palette, AttendanceToday.Segment segment) {
        String name = segment.location == null ? context.getString(R.string.attendance_widget_working) : segment.location;
        CharSequence times = segment.isOpen
            ? untilNow(context, segment.clockInTime, palette)
            : context.getString(R.string.attendance_widget_time_span, segment.startTime, segment.endTime);
        return new Row(segment.location, false, name, times, AttendanceToday.segmentMinutes(segment, entry.date));
    }

    @Nullable
    private static Row leaveRow(Context context, AttendanceWidgetEntry entry) {
        if (entry.leave == null) return null;
        ActiveLeave.Span span = entry.leave.today(entry.date, entry.timeZone);
        if (span == null) return null;
        String name = entry.leave.kindName == null ? context.getString(R.string.attendance_widget_leave) : entry.leave.kindName;
        String times = span.isWholeDay
            ? context.getString(R.string.attendance_widget_whole_day)
            : context.getString(R.string.attendance_widget_time_span, span.startTime, span.endTime);
        return new Row(null, true, name, times, null);
    }

    private static CharSequence untilNow(Context context, String start, AttendanceWidgetPalette palette) {
        String now = context.getString(R.string.attendance_widget_now);
        SpannableString text = new SpannableString(context.getString(R.string.attendance_widget_time_span, start, now));
        int muted = palette.color(R.color.attendance_widget_muted_foreground);
        int faded = Color.argb(Math.round(Color.alpha(muted) * nowAlpha), Color.red(muted), Color.green(muted), Color.blue(muted));
        text.setSpan(new ForegroundColorSpan(faded), text.length() - now.length(), text.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        return text;
    }

    private static void drawRow(Context context, RemoteViews views, int[] slot, Row row, AttendanceWidgetPalette palette) {
        views.setViewVisibility(slot[0], View.VISIBLE);
        if (row.isLeave) {
            palette.markLeave(views, slot[1]);
        } else {
            palette.tintMarker(views, slot[1], row.location);
        }
        views.setTextViewText(slot[2], row.name);
        views.setTextViewText(slot[3], row.times);
        views.setViewVisibility(slot[4], row.minutes == null ? View.GONE : View.VISIBLE);
        if (row.minutes == null) return;
        views.setTextViewText(
            slot[4],
            AttendanceDurationText.of(context, row.minutes, palette.color(R.color.attendance_widget_foreground))
        );
    }

    private static final class Row {

        @Nullable
        final String location;

        final boolean isLeave;
        final String name;
        final CharSequence times;

        @Nullable
        final Integer minutes;

        Row(@Nullable String location, boolean isLeave, String name, CharSequence times, @Nullable Integer minutes) {
            this.location = location;
            this.isLeave = isLeave;
            this.name = name;
            this.times = times;
            this.minutes = minutes;
        }
    }
}
