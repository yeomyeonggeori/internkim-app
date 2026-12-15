package ai.intern.kim.attendance;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import androidx.annotation.Nullable;

final class AttendanceWidgetActions {

    private AttendanceWidgetActions() {}

    static PendingIntent action(Context context, String action, @Nullable String location) {
        Intent intent = new Intent(context, AttendanceWidgetProvider.class).setAction(action);
        if (location != null) {
            intent.putExtra(AttendanceWidgetProvider.locationExtra, location);
            intent.setData(Uri.fromParts("attendance", location, null));
        }
        return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    static PendingIntent openApp(Context context) {
        Intent intent = AttendanceAppLaunch.openingIntent(context);
        return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }
}
