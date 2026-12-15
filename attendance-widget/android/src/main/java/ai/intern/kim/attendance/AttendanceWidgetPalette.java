package ai.intern.kim.attendance;

import android.content.Context;
import android.content.res.Configuration;
import android.os.Build;
import android.widget.RemoteViews;
import androidx.annotation.Nullable;
import java.util.List;

final class AttendanceWidgetPalette {

    private static final int noFilter = 0;

    @Nullable
    private final Integer surfaceTint;

    @Nullable
    private final Integer trackTint;

    private final Context context;
    private final List<WorkLocation> locations;

    private AttendanceWidgetPalette(
        Context context,
        List<WorkLocation> locations,
        @Nullable Integer surfaceTint,
        @Nullable Integer trackTint
    ) {
        this.context = context;
        this.locations = locations;
        this.surfaceTint = surfaceTint;
        this.trackTint = trackTint;
    }

    static AttendanceWidgetPalette of(Context context, AttendanceWidgetEntry entry) {
        Integer working = entry.today.isWorking() ? colorNamed(entry.today.location(), entry.locations) : null;
        if (working == null || isNight(context)) return new AttendanceWidgetPalette(context, entry.locations, null, null);
        return new AttendanceWidgetPalette(
            context,
            entry.locations,
            AttendanceSurfaceTint.surface(working),
            AttendanceSurfaceTint.track(working)
        );
    }

    void tintSurface(RemoteViews views, int surface) {
        views.setInt(surface, "setColorFilter", surfaceTint == null ? noFilter : surfaceTint);
    }

    int track() {
        return trackTint == null ? context.getColor(R.color.attendance_widget_muted) : trackTint;
    }

    int location(@Nullable String name) {
        Integer color = colorNamed(name, locations);
        return color == null ? context.getColor(R.color.attendance_widget_muted_foreground) : color;
    }

    void tintMarker(RemoteViews views, int marker, @Nullable String name) {
        Integer color = colorNamed(name, locations);
        views.setImageViewResource(marker, R.drawable.attendance_widget_marker);
        views.setInt(marker, "setColorFilter", color == null ? noFilter : color);
    }

    void markLeave(RemoteViews views, int marker) {
        views.setImageViewResource(marker, R.drawable.attendance_widget_marker_leave);
        views.setInt(marker, "setColorFilter", noFilter);
    }

    void tintChip(RemoteViews views, int outline, int label, String name) {
        Integer color = colorNamed(name, locations);
        if (color == null) {
            views.setInt(outline, "setColorFilter", noFilter);
            resetTextColor(views, label, R.color.attendance_widget_foreground);
            return;
        }
        views.setInt(outline, "setColorFilter", AttendanceSurfaceTint.chip(color, context.getColor(R.color.attendance_widget_border)));
        views.setTextColor(label, AttendanceSurfaceTint.chip(color, context.getColor(R.color.attendance_widget_foreground)));
    }

    int color(int resource) {
        return context.getColor(resource);
    }

    private void resetTextColor(RemoteViews views, int label, int resource) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            views.setColorStateList(label, "setTextColor", resource);
        } else {
            views.setTextColor(label, context.getColor(resource));
        }
    }

    private static boolean isNight(Context context) {
        int mode = context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return mode == Configuration.UI_MODE_NIGHT_YES;
    }

    @Nullable
    private static Integer colorNamed(@Nullable String name, List<WorkLocation> locations) {
        if (name == null) return null;
        for (WorkLocation location : locations) {
            if (location.name.equals(name)) return AttendanceSurfaceTint.parsed(location.color);
        }
        return null;
    }
}
