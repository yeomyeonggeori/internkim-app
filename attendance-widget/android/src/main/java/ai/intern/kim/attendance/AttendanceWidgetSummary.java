package ai.intern.kim.attendance;

import android.content.Context;
import android.view.View;
import android.widget.RemoteViews;
import androidx.annotation.Nullable;
import java.util.ArrayList;
import java.util.List;

final class AttendanceWidgetSummary {

    private AttendanceWidgetSummary() {}

    static void draw(
        Context context,
        RemoteViews views,
        AttendanceWidgetEntry entry,
        AttendanceWidgetPalette palette,
        AttendanceWidgetPhase phase,
        @Nullable Message message,
        AttendanceWidgetSize size
    ) {
        drawName(views, entry.personName);
        drawStatus(context, views, entry, palette, phase);
        drawWorkedTime(context, views, entry, palette);
        drawMessage(views, message);
        views.setImageViewBitmap(
            R.id.attendance_widget_day_bar,
            AttendanceDayBar.draw(context, fills(entry, palette, phase), palette.track(), size.barWidthDP())
        );
    }

    @Nullable
    static Message message(
        Context context,
        AttendanceWidgetEntry entry,
        AttendanceWidgetPhase phase,
        @Nullable String refusal
    ) {
        if (refusal != null) return new Message(refusal, true);
        if (phase == AttendanceWidgetPhase.working || phase == AttendanceWidgetPhase.onLeave || entry.hasUnclosedEarlierClockIn()) return null;
        if (entry.locations.isEmpty()) return new Message(context.getString(R.string.attendance_widget_no_workplace), true);
        return null;
    }

    private static void drawName(RemoteViews views, @Nullable String personName) {
        views.setViewVisibility(R.id.attendance_widget_name, personName == null ? View.GONE : View.VISIBLE);
        if (personName != null) views.setTextViewText(R.id.attendance_widget_name, personName);
    }

    private static void drawStatus(
        Context context,
        RemoteViews views,
        AttendanceWidgetEntry entry,
        AttendanceWidgetPalette palette,
        AttendanceWidgetPhase phase
    ) {
        boolean isQuiet = phase == AttendanceWidgetPhase.beforeClockIn;
        views.setViewVisibility(R.id.attendance_widget_status_quiet, isQuiet ? View.VISIBLE : View.GONE);
        views.setViewVisibility(R.id.attendance_widget_status_badge, isQuiet ? View.GONE : View.VISIBLE);
        views.setTextViewText(R.id.attendance_widget_status_badge, context.getString(badgeLabel(phase)));

        String location = phase == AttendanceWidgetPhase.working ? entry.today.location() : null;
        views.setViewVisibility(R.id.attendance_widget_chip, location == null ? View.GONE : View.VISIBLE);
        if (location == null) return;
        views.setTextViewText(R.id.attendance_widget_chip_label, location);
        palette.tintChip(views, R.id.attendance_widget_chip_outline, R.id.attendance_widget_chip_label, location);
    }

    private static int badgeLabel(AttendanceWidgetPhase phase) {
        if (phase == AttendanceWidgetPhase.working) return R.string.attendance_widget_working;
        if (phase == AttendanceWidgetPhase.onLeave) return R.string.attendance_widget_on_leave;
        if (phase == AttendanceWidgetPhase.clockedOut) return R.string.attendance_widget_clock_out;
        return R.string.attendance_widget_before_clock_in;
    }

    private static void drawWorkedTime(Context context, RemoteViews views, AttendanceWidgetEntry entry, AttendanceWidgetPalette palette) {
        int minutes = entry.today.elapsedMinutes(entry.date);
        boolean isDimmed = !entry.today.isWorking() && minutes == 0;
        int color = palette.color(isDimmed ? R.color.attendance_widget_foreground_dimmed : R.color.attendance_widget_foreground);
        views.setTextViewText(R.id.attendance_widget_worked, AttendanceDurationText.of(context, minutes, color));
        views.setTextColor(R.id.attendance_widget_worked, color);
    }

    private static void drawMessage(RemoteViews views, @Nullable Message message) {
        boolean isDestructive = message != null && message.isDestructive;
        boolean isQuiet = message != null && !message.isDestructive;
        views.setViewVisibility(R.id.attendance_widget_caption, message == null ? View.VISIBLE : View.GONE);
        views.setViewVisibility(R.id.attendance_widget_message, isDestructive ? View.VISIBLE : View.GONE);
        views.setViewVisibility(R.id.attendance_widget_message_quiet, isQuiet ? View.VISIBLE : View.GONE);
        if (message == null) return;
        views.setTextViewText(isDestructive ? R.id.attendance_widget_message : R.id.attendance_widget_message_quiet, message.text);
    }

    private static List<AttendanceDayBar.Fill> fills(AttendanceWidgetEntry entry, AttendanceWidgetPalette palette, AttendanceWidgetPhase phase) {
        List<AttendanceDayBar.Fill> fills = new ArrayList<>();
        for (AttendanceToday.Bar bar : entry.today.bars(entry.currentTime())) {
            fills.add(new AttendanceDayBar.Fill(palette.location(bar.location), bar.widthPercent));
        }
        if (phase != AttendanceWidgetPhase.onLeave || entry.leave == null) return fills;
        ActiveLeave.Span span = entry.leave.today(entry.date, entry.timeZone);
        if (span != null) fills.add(new AttendanceDayBar.Fill(palette.color(R.color.attendance_widget_leave), span.widthPercent()));
        return fills;
    }

    static final class Message {

        final String text;
        final boolean isDestructive;

        Message(String text, boolean isDestructive) {
            this.text = text;
            this.isDestructive = isDestructive;
        }
    }
}
