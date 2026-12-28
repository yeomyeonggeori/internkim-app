package ai.intern.kim.attendance;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import java.util.TimeZone;
import org.json.JSONException;
import org.json.JSONObject;
import org.junit.Test;

public class ActiveLeaveTest {

    private static final TimeZone seoul = TimeZone.getTimeZone("Asia/Seoul");
    private static final long wednesdayAfternoon = CompanyClock.moment("2026-09-23T05:30:00Z");

    @Test
    public void noActiveLeaveDecodesAsNone() throws JSONException {
        assertNull(ActiveLeave.of(new JSONObject("{\"activeLeave\":null}")));
    }

    @Test
    public void anActiveLeaveKeepsItsKindAndItsSpan() throws JSONException {
        ActiveLeave leave = ActiveLeave.of(
            new JSONObject(
                "{\"activeLeave\":{\"leaveID\":\"l1\",\"kindID\":\"annual\",\"kindName\":\"연차\",\"days\":1,"
                    + "\"startsAt\":\"2026-09-23T00:00:00Z\",\"endsAt\":\"2026-09-23T09:00:00Z\"}}"
            )
        );

        assertNotNull(leave);
        assertEquals("연차", leave.kindName);
        assertTrue(leave.isActive(wednesdayAfternoon));
        assertFalse(leave.isActive(CompanyClock.moment("2026-09-23T09:00:00Z")));
        ActiveLeave.Span span = leave.today(wednesdayAfternoon, seoul);
        assertNotNull(span);
        assertEquals("09:00", span.startTime);
        assertEquals("18:00", span.endTime);
        assertFalse(span.isWholeDay);
        assertEquals(37.5, span.widthPercent(), 0.001);
    }

    @Test
    public void aLeaveWithoutAKindNameDecodesWithNone() throws JSONException {
        ActiveLeave leave = ActiveLeave.of(
            new JSONObject(
                "{\"activeLeave\":{\"leaveID\":\"l1\",\"kindID\":\"sick\",\"kindName\":null,\"days\":1,"
                    + "\"startsAt\":\"2026-09-23T00:00:00Z\",\"endsAt\":\"2026-09-23T09:00:00Z\"}}"
            )
        );

        assertNotNull(leave);
        assertNull(leave.kindName);
    }

    @Test
    public void aLeaveCoveringTheWholeDayFillsTheDay() {
        ActiveLeave leave = new ActiveLeave(null, "2026-09-21T15:00:00Z", "2026-09-24T15:00:00Z");
        ActiveLeave.Span span = leave.today(wednesdayAfternoon, seoul);

        assertNotNull(span);
        assertTrue(span.isWholeDay);
        assertEquals("00:00", span.startTime);
        assertEquals("24:00", span.endTime);
        assertEquals(100, span.widthPercent(), 0.001);
    }

    @Test
    public void aLeaveOnAnotherDayHasNoSpanToday() {
        ActiveLeave leave = new ActiveLeave(null, "2026-09-24T00:00:00Z", "2026-09-24T09:00:00Z");

        assertNull(leave.today(wednesdayAfternoon, seoul));
    }

    @Test
    public void anUnclosedEarlierClockInIsDetectedOnlyWhenNotWorkingToday() {
        AttendanceWidgetEntry stale = new AttendanceWidgetEntry(
            wednesdayAfternoon,
            AttendanceToday.nothing(),
            java.util.Collections.emptyList(),
            seoul,
            null,
            false,
            null,
            null,
            "2026-09-21T00:00:00Z"
        );
        assertTrue(stale.hasUnclosedEarlierClockIn());

        AttendanceWidgetEntry sameDay = new AttendanceWidgetEntry(
            wednesdayAfternoon,
            AttendanceToday.nothing(),
            java.util.Collections.emptyList(),
            seoul,
            null,
            false,
            null,
            null,
            "2026-09-23T00:00:00Z"
        );
        assertFalse(sameDay.hasUnclosedEarlierClockIn());
    }
}
