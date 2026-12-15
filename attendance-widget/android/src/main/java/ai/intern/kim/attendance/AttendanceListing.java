package ai.intern.kim.attendance;

import androidx.annotation.Nullable;
import java.util.Collections;
import java.util.List;

final class AttendanceListing {

    final List<AttendanceRow> rows;

    @Nullable
    final String personName;

    AttendanceListing(List<AttendanceRow> rows, @Nullable String personName) {
        this.rows = Collections.unmodifiableList(rows);
        this.personName = personName;
    }
}
