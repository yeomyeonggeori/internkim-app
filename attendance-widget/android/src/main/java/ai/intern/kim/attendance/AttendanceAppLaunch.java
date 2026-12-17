package ai.intern.kim.attendance;

import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import java.util.Objects;

final class AttendanceAppLaunch {

    private static final Uri attendancePage = Uri.parse("ai.intern.kim.widget:/attendance/");

    private AttendanceAppLaunch() {}

    static Intent openingIntent(Context context) {
        Intent launch = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        return Objects.requireNonNull(launch, "the app declares no launcher activity for the widget to open")
            .setAction(Intent.ACTION_VIEW)
            .setData(attendancePage)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
    }
}
