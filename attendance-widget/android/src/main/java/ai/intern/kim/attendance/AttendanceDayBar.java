package ai.intern.kim.attendance;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import java.util.List;

final class AttendanceDayBar {

    private static final int fallbackWidthDP = 120;
    private static final int heightDP = 6;

    private AttendanceDayBar() {}

    static Bitmap draw(Context context, List<Fill> fills, int trackColor, int widthDP) {
        float density = context.getResources().getDisplayMetrics().density;
        int width = Math.round((widthDP > 0 ? widthDP : fallbackWidthDP) * density);
        int height = Math.round(heightDP * density);
        Bitmap bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(bitmap);
        RectF track = new RectF(0, 0, width, height);
        float radius = height / 2f;

        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(trackColor);
        canvas.drawRoundRect(track, radius, radius, paint);

        Path rounded = new Path();
        rounded.addRoundRect(track, radius, radius, Path.Direction.CW);
        canvas.clipPath(rounded);

        float start = 0;
        for (Fill fill : fills) {
            float fillWidth = (float) (width * Math.min(1, fill.widthPercent / 100));
            paint.setColor(fill.color);
            canvas.drawRect(start, 0, start + fillWidth, height, paint);
            start += fillWidth;
        }
        return bitmap;
    }

    static final class Fill {

        final int color;
        final double widthPercent;

        Fill(int color, double widthPercent) {
            this.color = color;
            this.widthPercent = widthPercent;
        }
    }
}
