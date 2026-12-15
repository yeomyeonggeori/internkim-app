package ai.intern.kim.attendance;

import androidx.annotation.Nullable;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.TimeZone;

final class AttendanceToday {

    private static final int minutesPerDay = 1440;
    private static final long millisPerMinute = 60_000;

    final List<Segment> segments;

    AttendanceToday(List<Segment> segments) {
        this.segments = Collections.unmodifiableList(segments);
    }

    static AttendanceToday nothing() {
        return new AttendanceToday(new ArrayList<>());
    }

    int workedMinutes() {
        int worked = 0;
        for (Segment segment : segments) worked += segment.workedMinutes;
        return worked;
    }

    @Nullable
    Segment activeSegment() {
        for (int index = segments.size() - 1; index >= 0; index--) {
            if (segments.get(index).isOpen) return segments.get(index);
        }
        return null;
    }

    boolean isWorking() {
        return activeSegment() != null;
    }

    @Nullable
    String location() {
        Segment active = activeSegment();
        return active == null ? null : active.location;
    }

    @Nullable
    String clockInTime() {
        return segments.isEmpty() ? null : segments.get(segments.size() - 1).clockInTime;
    }

    @Nullable
    String clockOutTime() {
        for (int index = segments.size() - 1; index >= 0; index--) {
            if (segments.get(index).clockOutTime != null) return segments.get(index).clockOutTime;
        }
        return null;
    }

    long elapsedMillis(long now) {
        long worked = workedMinutes() * millisPerMinute;
        Segment active = activeSegment();
        if (active == null) return worked;
        return worked + Math.max(0, now - active.clockInAt);
    }

    int elapsedMinutes(long now) {
        return (int) Math.round(elapsedMillis(now) / (double) millisPerMinute);
    }

    static int segmentMinutes(Segment segment, long now) {
        if (!segment.isOpen) return segment.workedMinutes;
        return (int) Math.round(Math.max(0, now - segment.clockInAt) / (double) millisPerMinute);
    }

    List<Bar> bars(String currentTime) {
        List<Bar> bars = new ArrayList<>();
        for (Segment segment : segments) {
            String end = segment.isOpen ? currentTime : (segment.endTime == null ? segment.startTime : segment.endTime);
            bars.add(new Bar(segment.location, dayWidthPercent(segment.startTime, end)));
        }
        return bars;
    }

    static AttendanceToday of(List<AttendanceRow> rows, long now, TimeZone timeZone) {
        String today = CompanyClock.day(now, timeZone);
        List<AttendanceRow> ordered = new ArrayList<>(rows);
        ordered.sort(Comparator.comparing(row -> row.occurredAt));
        List<Segment> segments = new ArrayList<>();
        PlacedRow open = null;

        for (AttendanceRow row : ordered) {
            PlacedRow placed = PlacedRow.of(row, timeZone);
            if (placed == null) continue;
            if (AttendanceRow.clockIn.equals(row.kind)) {
                if (open != null && !outlivedItsDay(open.moment, placed.moment)) {
                    addIfPresent(segments, closedSegment(today, open, placed, null));
                }
                open = placed;
                continue;
            }
            if (open == null) continue;
            if (!outlivedItsDay(open.moment, placed.moment)) {
                addIfPresent(segments, closedSegment(today, open, placed, placed.time));
            }
            open = null;
        }

        if (open != null && minutesBetween(open.moment, now) <= minutesPerDay) {
            addIfPresent(segments, openSegment(today, open));
        }
        return new AttendanceToday(segments);
    }

    private static void addIfPresent(List<Segment> segments, @Nullable Segment segment) {
        if (segment != null) segments.add(segment);
    }

    @Nullable
    private static Segment closedSegment(String day, PlacedRow clockIn, PlacedRow end, @Nullable String clockOutTime) {
        if (day.compareTo(clockIn.day) < 0 || day.compareTo(end.day) > 0) return null;
        String startTime = day.equals(clockIn.day) ? clockIn.time : "00:00";
        String endTime = day.equals(end.day) ? end.time : "24:00";
        int worked = localMinutes(endTime) - localMinutes(startTime);
        if (worked <= 0) return null;
        return new Segment(clockIn.row.location, startTime, endTime, worked, false, clockIn.time, clockIn.moment, clockOutTime);
    }

    @Nullable
    private static Segment openSegment(String day, PlacedRow clockIn) {
        if (day.compareTo(clockIn.day) < 0) return null;
        String startTime = day.equals(clockIn.day) ? clockIn.time : "00:00";
        return new Segment(clockIn.row.location, startTime, null, 0, true, clockIn.time, clockIn.moment, null);
    }

    private static boolean outlivedItsDay(long start, long end) {
        return minutesBetween(start, end) > minutesPerDay;
    }

    private static int minutesBetween(long start, long end) {
        if (end <= start) return 0;
        return (int) Math.round((end - start) / (double) millisPerMinute);
    }

    static double dayWidthPercent(String startTime, String endTime) {
        int start = clamp(localMinutes(startTime));
        int end = clamp(Math.max(start, localMinutes(endTime)));
        return Math.min(100, Math.max(1, (end - start) / (double) minutesPerDay * 100));
    }

    private static int clamp(int minutes) {
        return Math.min(minutesPerDay, Math.max(0, minutes));
    }

    static int localMinutes(String localTime) {
        String[] parts = localTime.split(":");
        return wholeNumber(parts, 0) * 60 + wholeNumber(parts, 1);
    }

    private static int wholeNumber(String[] parts, int index) {
        if (index >= parts.length) return 0;
        try {
            return Integer.parseInt(parts[index]);
        } catch (NumberFormatException notANumber) {
            return 0;
        }
    }

    static final class Segment {

        @Nullable
        final String location;

        final String startTime;

        @Nullable
        final String endTime;

        final int workedMinutes;
        final boolean isOpen;
        final String clockInTime;
        final long clockInAt;

        @Nullable
        final String clockOutTime;

        Segment(
            @Nullable String location,
            String startTime,
            @Nullable String endTime,
            int workedMinutes,
            boolean isOpen,
            String clockInTime,
            long clockInAt,
            @Nullable String clockOutTime
        ) {
            this.location = location;
            this.startTime = startTime;
            this.endTime = endTime;
            this.workedMinutes = workedMinutes;
            this.isOpen = isOpen;
            this.clockInTime = clockInTime;
            this.clockInAt = clockInAt;
            this.clockOutTime = clockOutTime;
        }
    }

    private static final class PlacedRow {

        final AttendanceRow row;
        final long moment;
        final String day;
        final String time;

        private PlacedRow(AttendanceRow row, long moment, TimeZone timeZone) {
            this.row = row;
            this.moment = moment;
            this.day = CompanyClock.day(moment, timeZone);
            this.time = CompanyClock.time(moment, timeZone);
        }

        @Nullable
        static PlacedRow of(AttendanceRow row, TimeZone timeZone) {
            Long moment = CompanyClock.moment(row.occurredAt);
            return moment == null ? null : new PlacedRow(row, moment, timeZone);
        }
    }

    static final class Bar {

        @Nullable
        final String location;

        final double widthPercent;

        Bar(@Nullable String location, double widthPercent) {
            this.location = location;
            this.widthPercent = widthPercent;
        }
    }
}
