package app.intern.kim.attendance;

import java.util.Collections;
import java.util.List;

final class CompanySettings {

    final List<WorkLocation> workLocations;

    CompanySettings(List<WorkLocation> workLocations) {
        this.workLocations = Collections.unmodifiableList(workLocations);
    }
}
