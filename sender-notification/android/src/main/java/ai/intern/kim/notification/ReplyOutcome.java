package ai.intern.kim.notification;

import android.content.Context;
import android.content.Intent;
import androidx.core.app.NotificationCompat;
import androidx.core.app.NotificationManagerCompat;

public final class ReplyOutcome {

    private ReplyOutcome() {}

    public static void sent(Context context, SentReply reply) {
        NotificationManagerCompat.from(context).cancel(reply.tag, 0);
    }

    public static void unanswered(Context context, Intent opening, Intent replying, SentReply reply) {
        SentNotification sent = new SentNotification(reply.messageID, reply.data);
        new SenderNotificationPoster(context, opening, replying)
            .restore(sent, SenderPicture.of(context, sent.pictureURL), MessagePicture.of(sent.imageURL));
    }

    public static void notSent(Context context, Intent opening, SentReply reply) {
        NotificationCompat.Builder builder = new NotificationCompat.Builder(context, SenderNotificationPoster.channelID)
            .setSmallIcon(context.getApplicationInfo().icon)
            .setContentTitle(context.getString(R.string.notification_reply_not_sent))
            .setContentText(reply.typed)
            .setStyle(new NotificationCompat.BigTextStyle().bigText(reply.typed))
            .setCategory(NotificationCompat.CATEGORY_ERROR)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setContentIntent(ConversationOpening.of(context, opening, reply.messageID, reply.data, reply.tag));
        if (NotificationManagerCompat.from(context).areNotificationsEnabled()) {
            NotificationManagerCompat.from(context).notify(reply.tag, 0, builder.build());
        }
    }
}
