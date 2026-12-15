package ai.intern.kim.attendance;

import java.util.ArrayList;
import java.util.List;

final class AttendancePickerLocations {

    private AttendancePickerLocations() {}

    static List<WorkLocation> offered(AttendanceToday today, AttendanceDefaultWorkplace choice, List<WorkLocation> locations) {
        if (!today.isWorking()) return AttendanceDefaultWorkplace.others(choice.location, locations);
        String current = today.location();
        List<WorkLocation> offered = new ArrayList<>();
        for (WorkLocation location : locations) {
            if (!location.name.equals(current)) offered.add(location);
        }
        return offered;
    }
}
