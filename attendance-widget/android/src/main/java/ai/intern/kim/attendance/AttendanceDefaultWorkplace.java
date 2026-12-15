package ai.intern.kim.attendance;

import androidx.annotation.Nullable;
import java.util.ArrayList;
import java.util.List;

final class AttendanceDefaultWorkplace {

    @Nullable
    final WorkLocation location;

    private AttendanceDefaultWorkplace(@Nullable WorkLocation location) {
        this.location = location;
    }

    static AttendanceDefaultWorkplace of(@Nullable String configured, List<WorkLocation> locations) {
        for (WorkLocation location : locations) {
            if (location.name.equals(configured)) return new AttendanceDefaultWorkplace(location);
        }
        return new AttendanceDefaultWorkplace(locations.isEmpty() ? null : locations.get(0));
    }

    static List<WorkLocation> others(@Nullable WorkLocation chosen, List<WorkLocation> locations) {
        List<WorkLocation> others = new ArrayList<>();
        for (WorkLocation location : locations) {
            if (chosen == null || !location.name.equals(chosen.name)) others.add(location);
        }
        return others;
    }
}
