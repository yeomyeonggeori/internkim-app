package ai.intern.kim.notification;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;

import java.util.HashMap;
import java.util.Map;
import org.json.JSONException;
import org.json.JSONObject;
import org.junit.Test;

public class ReplyTargetTest {

    @Test
    public void aGroupMessageIsAnsweredInItsChannelAsTheRequester() throws JSONException {
        Map<String, String> data = new HashMap<>();
        data.put("replyConversationID", "channel-1");
        data.put("replyKind", "group");
        ReplyTarget target = ReplyTarget.from(data);
        assertNotNull(target);

        JSONObject input = target.messageSendInput("곧 갈게요");
        assertEquals("channel", input.getString("targetType"));
        assertEquals("channel-1", input.getString("channelID"));
        assertEquals("곧 갈게요", input.getString("message"));
        assertEquals("requester", input.getString("sender"));
        assertEquals(4, input.length());
    }

    @Test
    public void aDirectMessageIsAnsweredToItsSender() throws JSONException {
        Map<String, String> data = new HashMap<>();
        data.put("replyConversationID", "conversation-1");
        data.put("replyKind", "dm");
        data.put("replySenderID", "member-7");
        ReplyTarget target = ReplyTarget.from(data);
        assertNotNull(target);

        JSONObject input = target.messageSendInput("확인했습니다");
        assertEquals("directMessage", input.getString("targetType"));
        assertEquals("member-7", input.getString("personHint"));
        assertEquals("확인했습니다", input.getString("message"));
        assertFalse(input.has("channelID"));
        assertEquals(3, input.length());
    }

    @Test
    public void aDirectMessageFromTheAgentIsAnsweredToTheAgentWithoutNamingAnyone() throws JSONException {
        Map<String, String> data = new HashMap<>();
        data.put("replyConversationID", "conversation-agent");
        data.put("replyKind", "agent");
        ReplyTarget target = ReplyTarget.from(data);
        assertNotNull(target);

        JSONObject input = target.messageSendInput("고마워요");
        assertEquals("directMessage", input.getString("targetType"));
        assertEquals("고마워요", input.getString("message"));
        assertFalse(input.has("personHint"));
        assertFalse(input.has("sender"));
        assertEquals(2, input.length());
    }

    @Test
    public void aPushWithoutAConversationOrKindOffersNoReply() {
        Map<String, String> withoutKind = new HashMap<>();
        withoutKind.put("replyConversationID", "channel-1");
        assertNull(ReplyTarget.from(withoutKind));

        Map<String, String> withoutConversation = new HashMap<>();
        withoutConversation.put("replyKind", "group");
        assertNull(ReplyTarget.from(withoutConversation));

        Map<String, String> plainNotification = new HashMap<>();
        plainNotification.put("title", "박예시");
        plainNotification.put("body", "안녕하세요");
        assertNull(ReplyTarget.from(plainNotification));
    }

    @Test
    public void aDirectMessageWithoutItsSenderOrAnUnknownKindOffersNoReply() {
        Map<String, String> directWithoutSender = new HashMap<>();
        directWithoutSender.put("replyConversationID", "conversation-1");
        directWithoutSender.put("replyKind", "dm");
        assertNull(ReplyTarget.from(directWithoutSender));

        Map<String, String> unknownKind = new HashMap<>();
        unknownKind.put("replyConversationID", "conversation-1");
        unknownKind.put("replyKind", "thread");
        assertNull(ReplyTarget.from(unknownKind));
    }
}
