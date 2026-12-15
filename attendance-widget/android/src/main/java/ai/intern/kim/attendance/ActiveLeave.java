package ai.intern.kim.attendance;

import androidx.annotation.Nullable;
import java.util.TimeZone;
import org.json.JSONException;
import org.json.JSONObject;

final class ActiveLeave {

    private static final String endOfDay = "24:00";

    @Nullable
    final String kindName;

    final String startsAt;
    final String endsAt;

    ActiveLeave(@Nullable String kindName, String startsAt, String endsAt) {
        this.kindName = kindName;
        this.startsAt = startsAt;
        this.endsAt = endsAt;
    }

    @Nullable
    static ActiveLeave of(JSONObject currentAttendance) throws JSONException {
        JSONObject leave = currentAttendance.optJSONObject("activeLeave");
        if (leave == null) return null;
        String kindName = leave.isNull("kindName") ? null : leave.getString("kindName");
        return new ActiveLeave(kindName, leave.getString("startsAt"), leave.getString("endsAt"));
    }

    boolean isActive(long now) {
        Long start = CompanyClock.moment(startsAt);
        Long end = CompanyClock.moment(endsAt);
        return start != null && end != null && start <= now && now < end;
    }

    @Nullable
    Span today(long now, TimeZone timeZone) {
        Long start = CompanyClock.moment(startsAt);
        Long end = CompanyClock.moment(endsAt);
        if (start == null || end == null) return null;
        long dayStart = CompanyClock.startOfDay(now, timeZone);
        long dayEnd = CompanyClock.startOfDayAfter(dayStart, 1, timeZone);
        if (end <= dayStart || start >= dayEnd) return null;
        String startTime = start <= dayStart ? "00:00" : CompanyClock.time(start, timeZone);
        String endTime = end >= dayEnd ? endOfDay : CompanyClock.time(end, timeZone);
        return new Span(startTime, endTime, start <= dayStart && end >= dayEnd);
    }

    static final class Span {

        final String startTime;
        final String endTime;
        final boolean isWholeDay;

        Span(String startTime, String endTime, boolean isWholeDay) {
            this.startTime = startTime;
            this.endTime = endTime;
            this.isWholeDay = isWholeDay;
        }

        double widthPercent() {
            return AttendanceToday.dayWidthPercent(startTime, endTime);
        }
    }
}
