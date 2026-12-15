package ai.intern.kim.attendance;

enum AttendanceWidgetPhase {
    beforeClockIn,
    working,
    clockedOut,
    onLeave;

    static AttendanceWidgetPhase of(AttendanceWidgetEntry entry) {
        if (entry.today.isWorking()) return working;
        if (entry.isOnLeave()) return onLeave;
        return entry.today.segments.isEmpty() ? beforeClockIn : clockedOut;
    }
}
