package ai.intern.kim.attendance;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

import org.junit.Test;

public class AttendanceSurfaceTintTest {

    private static final int office = 0xFF3B82F6;
    private static final int lightBorder = 0xFFE4E4E7;
    private static final int lightForeground = 0xFF09090B;
    private static final int darkBorder = 0xFF3B3B41;

    @Test
    public void aWorkLocationColorIsReadWithOrWithoutItsHash() {
        assertEquals(Integer.valueOf(office), AttendanceSurfaceTint.parsed("#3B82F6"));
        assertEquals(Integer.valueOf(office), AttendanceSurfaceTint.parsed("3b82f6"));
    }

    @Test
    public void anythingButSixHexDigitsIsNoColor() {
        assertNull(AttendanceSurfaceTint.parsed(null));
        assertNull(AttendanceSurfaceTint.parsed("#FFF"));
        assertNull(AttendanceSurfaceTint.parsed("#GGGGGG"));
    }

    @Test
    public void theSurfaceIsTheLocationColorMixedTwelvePercentIntoWhite() {
        assertEquals(0xFFE7F0FE, AttendanceSurfaceTint.surface(office));
        assertEquals(0xFFE2F7F0, AttendanceSurfaceTint.surface(0xFF10B981));
    }

    @Test
    public void theTrackIsTheLocationColorAtEighteenPercentAlpha() {
        assertEquals(0x2E3B82F6, AttendanceSurfaceTint.track(office));
    }

    @Test
    public void theChipMixesFortyFivePercentOfTheLocationIntoTheBorderAndTheText() {
        assertEquals(0xFF98B8EE, AttendanceSurfaceTint.chip(office, lightBorder));
        assertEquals(0xFF203F75, AttendanceSurfaceTint.chip(office, lightForeground));
        assertEquals(0xFF3B5B92, AttendanceSurfaceTint.chip(office, darkBorder));
    }
}
