package app.intern.kim.attendance;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.Arrays;
import java.util.Collections;
import java.util.TimeZone;
import org.junit.Test;

public class AttendanceOngoingNotificationTest {

    private static final TimeZone seoul = TimeZone.getTimeZone("Asia/Seoul");

    private final AttendanceRow clockIn = new AttendanceRow("e1", "clock_in", "2026-09-22T00:00:00Z", "재택");
    private final AttendanceRow clockOut = new AttendanceRow("e2", "clock_out", "2026-09-22T09:00:00Z", null);
    private final long clockInAt = CompanyClock.moment(clockIn.occurredAt);
    private final long sameDay = CompanyClock.moment("2026-09-22T03:00:00Z");

    @Test
    public void aMemberAtWorkSeesTheNotification() {
        AttendanceToday working = AttendanceToday.of(Collections.singletonList(clockIn), sameDay, seoul);
        assertTrue(AttendanceOngoingNotification.shows(working, null));
    }

    @Test
    public void aMemberWhoClockedOutSeesNone() {
        AttendanceToday done = AttendanceToday.of(Arrays.asList(clockIn, clockOut), sameDay, seoul);
        assertFalse(AttendanceOngoingNotification.shows(done, null));
    }

    @Test
    public void aNotificationSwipedAwayStaysAwayUntilTheNextClockIn() {
        AttendanceToday working = AttendanceToday.of(Collections.singletonList(clockIn), sameDay, seoul);
        assertFalse(AttendanceOngoingNotification.shows(working, clockInAt));
        assertTrue(AttendanceOngoingNotification.shows(working, clockInAt - 60_000));
    }
}
