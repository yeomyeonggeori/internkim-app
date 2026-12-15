package ai.intern.kim.attendance;

import android.appwidget.AppWidgetManager;
import android.os.Build;
import android.os.Bundle;
import android.util.SizeF;
import androidx.annotation.RequiresApi;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

final class AttendanceWidgetSize {

    private static final int mediumMinimumWidthDP = 250;
    private static final int tallMinimumHeightDP = 180;
    private static final int horizontalPaddingDP = 32;
    private static final int mediumSummaryWidthDP = 148;
    private static final int mediumRowsShown = 2;
    private static final int largeRowsShown = 3;

    final float widthDP;
    final float heightDP;

    AttendanceWidgetSize(float widthDP, float heightDP) {
        this.widthDP = widthDP;
        this.heightDP = heightDP;
    }

    static List<AttendanceWidgetSize> of(Bundle options) {
        List<AttendanceWidgetSize> sizes = new ArrayList<>();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            ArrayList<SizeF> offered = offeredSizes(options);
            if (offered != null) {
                for (SizeF size : offered) sizes.add(new AttendanceWidgetSize(size.getWidth(), size.getHeight()));
            }
        }
        if (sizes.isEmpty()) {
            sizes.add(
                new AttendanceWidgetSize(
                    options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0),
                    options.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 0)
                )
            );
        }
        return Collections.unmodifiableList(sizes);
    }

    @RequiresApi(Build.VERSION_CODES.S)
    @SuppressWarnings("deprecation")
    private static ArrayList<SizeF> offeredSizes(Bundle options) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            return options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES, SizeF.class);
        }
        return options.getParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES);
    }

    boolean isMedium() {
        return widthDP >= mediumMinimumWidthDP;
    }

    boolean isTall() {
        return heightDP >= tallMinimumHeightDP;
    }

    boolean isLarge() {
        return isMedium() && isTall();
    }

    int layout() {
        if (isLarge()) return R.layout.attendance_widget_large;
        return isMedium() ? R.layout.attendance_widget_medium : R.layout.attendance_widget;
    }

    int rowsShown() {
        if (isLarge()) return largeRowsShown;
        return isMedium() ? mediumRowsShown : 0;
    }

    int barWidthDP() {
        if (isMedium() && !isTall()) return mediumSummaryWidthDP;
        return Math.max(0, Math.round(widthDP) - horizontalPaddingDP);
    }

    SizeF asSize() {
        return new SizeF(widthDP, heightDP);
    }
}
