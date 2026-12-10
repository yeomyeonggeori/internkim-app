package ai.intern.kim.notification;

import android.content.Intent;
import android.os.Bundle;
import android.util.Log;
import androidx.annotation.Nullable;
import androidx.core.app.RemoteInput;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import org.json.JSONException;
import org.json.JSONObject;

public final class SentReply {

    static final String tagExtra = "ai.intern.kim.notification.reply.tag";
    static final String messageIDExtra = "ai.intern.kim.notification.reply.messageID";
    static final String dataExtra = "ai.intern.kim.notification.reply.data";
    static final String typedKey = "ai.intern.kim.notification.reply.typed";

    private static final String logTag = "SentReply";

    final String tag;
    final String messageID;
    final Map<String, String> data;
    final String typed;

    private SentReply(String tag, String messageID, Map<String, String> data, String typed) {
        this.tag = tag;
        this.messageID = messageID;
        this.data = Collections.unmodifiableMap(data);
        this.typed = typed;
    }

    @Nullable
    public static SentReply from(Intent intent) {
        String tag = intent.getStringExtra(tagExtra);
        if (tag == null || tag.isEmpty()) return null;
        String messageID = intent.getStringExtra(messageIDExtra);
        return new SentReply(tag, messageID == null ? "" : messageID, dataOf(intent.getBundleExtra(dataExtra)), typedIn(intent));
    }

    public boolean isBlank() {
        return typed.trim().isEmpty();
    }

    @Nullable
    public JSONObject messageSendInput() {
        ReplyTarget target = ReplyTarget.from(data);
        if (target == null) {
            Log.w(logTag, "the reply to " + tag + " names no conversation it can be sent to");
            return null;
        }
        try {
            return target.messageSendInput(typed);
        } catch (JSONException unwritable) {
            Log.w(logTag, "the reply to " + tag + " could not be written", unwritable);
            return null;
        }
    }

    static Bundle bundleOf(Map<String, String> data) {
        Bundle bundle = new Bundle();
        for (Map.Entry<String, String> entry : data.entrySet()) {
            bundle.putString(entry.getKey(), entry.getValue());
        }
        return bundle;
    }

    private static Map<String, String> dataOf(@Nullable Bundle bundle) {
        Map<String, String> data = new HashMap<>();
        if (bundle == null) return data;
        for (String key : bundle.keySet()) {
            String value = bundle.getString(key);
            if (value != null) data.put(key, value);
        }
        return data;
    }

    private static String typedIn(Intent intent) {
        Bundle results = RemoteInput.getResultsFromIntent(intent);
        CharSequence typed = results == null ? null : results.getCharSequence(typedKey);
        return typed == null ? "" : typed.toString();
    }
}
