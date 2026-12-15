package ai.intern.kim.attendance;

import static org.junit.Assert.assertEquals;

import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.TimeZone;
import org.junit.Test;

public class AttendancePickerLocationsTest {

    private static final TimeZone seoul = TimeZone.getTimeZone("Asia/Seoul");
    private static final long afternoon = CompanyClock.moment("2026-09-23T05:30:00Z");

    private final WorkLocation office = new WorkLocation("본사", "#3B82F6");
    private final WorkLocation home = new WorkLocation("재택", "#10B981");
    private final WorkLocation field = new WorkLocation("외근", "#F59E0B");
    private final List<WorkLocation> all = Arrays.asList(office, home, field);

    @Test
    public void whileWorkingThePickerOffersEveryLocationButTheCurrentOne() {
        AttendanceToday working = AttendanceToday.of(
            Collections.singletonList(new AttendanceRow("e1", "clock_in", "2026-09-23T00:00:00Z", "재택")),
            afternoon,
            seoul
        );
        AttendanceDefaultWorkplace choice = AttendanceDefaultWorkplace.of("본사", all);

        assertEquals(Arrays.asList(office, field), AttendancePickerLocations.offered(working, choice, all));
    }

    @Test
    public void beforeClockingInThePickerOffersEveryLocationButTheDefault() {
        AttendanceDefaultWorkplace choice = AttendanceDefaultWorkplace.of("재택", all);

        assertEquals(Arrays.asList(office, field), AttendancePickerLocations.offered(AttendanceToday.nothing(), choice, all));
    }
}
