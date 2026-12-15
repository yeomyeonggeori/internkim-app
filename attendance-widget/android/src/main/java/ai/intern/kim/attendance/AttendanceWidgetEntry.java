package ai.intern.kim.attendance;

import androidx.annotation.Nullable;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.TimeZone;

final class AttendanceWidgetEntry {

    final long date;
    final AttendanceToday today;
    final List<WorkLocation> locations;
    final TimeZone timeZone;

    @Nullable
    final String failure;

    final boolean isStale;

    @Nullable
    final ActiveLeave leave;

    @Nullable
    final String personName;

    AttendanceWidgetEntry(
        long date,
        AttendanceToday today,
        List<WorkLocation> locations,
        TimeZone timeZone,
        @Nullable String failure,
        boolean isStale,
        @Nullable ActiveLeave leave,
        @Nullable String personName
    ) {
        this.date = date;
        this.today = today;
        this.locations = Collections.unmodifiableList(locations);
        this.timeZone = timeZone;
        this.failure = failure;
        this.isStale = isStale;
        this.leave = leave;
        this.personName = personName;
    }

    static AttendanceWidgetEntry failed(long date, String failure, boolean isRetriedSoon) {
        return new AttendanceWidgetEntry(
            date,
            AttendanceToday.nothing(),
            new ArrayList<>(),
            TimeZone.getDefault(),
            failure,
            isRetriedSoon,
            null,
            null
        );
    }

    String currentTime() {
        return CompanyClock.time(date, timeZone);
    }

    boolean isOnLeave() {
        return leave != null && !today.isWorking() && leave.isActive(date);
    }
}
