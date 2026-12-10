package ai.intern.kim.notification;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import java.util.Map;

final class ConversationOpening {

    private static final String tapKey = "google.message_id";

    private ConversationOpening() {}

    static PendingIntent of(Context context, Intent opening, String messageID, Map<String, String> data, String standingTag) {
        Intent tapped = new Intent(opening).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        tapped.putExtra(tapKey, messageID);
        for (Map.Entry<String, String> entry : data.entrySet()) {
            tapped.putExtra(entry.getKey(), entry.getValue());
        }
        return PendingIntent.getActivity(
            context,
            standingTag.hashCode(),
            tapped,
            PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );
    }
}
