package ai.intern.kim.attendance;

import android.content.Context;
import android.util.Log;
import org.json.JSONException;
import org.json.JSONObject;

public final class PublicToolCall {

    private static final String logTag = "PublicToolCall";

    private PublicToolCall() {}

    public static boolean succeeds(Context context, String tool, JSONObject input) {
        try {
            AttendanceAPI.held(context).call(tool, input);
            return true;
        } catch (AttendanceAPI.Failure failure) {
            Log.w(logTag, tool + " was not answered: " + failure.getMessage(), failure);
            return false;
        } catch (JSONException unwritable) {
            Log.w(logTag, "the request to " + tool + " could not be written", unwritable);
            return false;
        }
    }
}
