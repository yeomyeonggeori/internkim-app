package ai.intern.kim.notification;

import androidx.annotation.Nullable;
import java.util.Map;
import org.json.JSONException;
import org.json.JSONObject;

public final class ReplyTarget {

    public static final String sendingTool = "message_send";

    private static final String conversationKey = "replyConversationID";
    private static final String kindKey = "replyKind";
    private static final String senderKey = "replySenderID";
    private static final String directMessage = "dm";
    private static final String group = "group";
    private static final String agent = "agent";

    public final String conversationID;
    public final String kind;
    public final String senderID;

    private ReplyTarget(String conversationID, String kind, String senderID) {
        this.conversationID = conversationID;
        this.kind = kind;
        this.senderID = senderID;
    }

    @Nullable
    public static ReplyTarget from(Map<String, String> data) {
        String conversationID = valueOf(data, conversationKey);
        String kind = valueOf(data, kindKey);
        String senderID = valueOf(data, senderKey);
        if (conversationID.isEmpty()) return null;
        if (group.equals(kind)) return new ReplyTarget(conversationID, kind, senderID);
        if (agent.equals(kind)) return new ReplyTarget(conversationID, kind, "");
        if (directMessage.equals(kind) && !senderID.isEmpty()) return new ReplyTarget(conversationID, kind, senderID);
        return null;
    }

    public JSONObject messageSendInput(String message) throws JSONException {
        if (group.equals(kind)) {
            return new JSONObject()
                .put("targetType", "channel")
                .put("channelID", conversationID)
                .put("message", message)
                .put("sender", "requester");
        }
        if (agent.equals(kind)) {
            return new JSONObject().put("targetType", "directMessage").put("message", message);
        }
        return new JSONObject().put("targetType", "directMessage").put("personHint", senderID).put("message", message);
    }

    private static String valueOf(Map<String, String> data, String key) {
        String value = data.get(key);
        return value == null ? "" : value.trim();
    }
}
