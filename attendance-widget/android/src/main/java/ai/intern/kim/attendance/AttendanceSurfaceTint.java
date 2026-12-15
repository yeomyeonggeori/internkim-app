package ai.intern.kim.attendance;

import androidx.annotation.Nullable;

final class AttendanceSurfaceTint {

    static final int white = 0xFFFFFFFF;

    private static final float surfaceShare = 0.12f;
    private static final float trackAlpha = 0.18f;
    private static final float chipShare = 0.45f;
    private static final int hexDigits = 6;
    private static final int opaque = 0xFF000000;

    private AttendanceSurfaceTint() {}

    @Nullable
    static Integer parsed(@Nullable String hex) {
        if (hex == null) return null;
        String digits = hex.startsWith("#") ? hex.substring(1) : hex;
        if (digits.length() != hexDigits) return null;
        try {
            return opaque | Integer.parseInt(digits, 16);
        } catch (NumberFormatException notAColor) {
            return null;
        }
    }

    static int surface(int locationColor) {
        return mixed(locationColor, white, surfaceShare);
    }

    static int track(int locationColor) {
        return withAlpha(locationColor, trackAlpha);
    }

    static int chip(int locationColor, int base) {
        return mixed(locationColor, base, chipShare);
    }

    static int mixed(int color, int base, float colorShare) {
        return opaque
            | mixedChannel(color, base, colorShare, 16) << 16
            | mixedChannel(color, base, colorShare, 8) << 8
            | mixedChannel(color, base, colorShare, 0);
    }

    static int withAlpha(int color, float alpha) {
        int channel = Math.round(((color >>> 24) & 0xFF) * alpha);
        return channel << 24 | (color & 0x00FFFFFF);
    }

    private static int mixedChannel(int color, int base, float colorShare, int shift) {
        int colorChannel = (color >> shift) & 0xFF;
        int baseChannel = (base >> shift) & 0xFF;
        return Math.round(colorChannel * colorShare + baseChannel * (1 - colorShare));
    }
}
