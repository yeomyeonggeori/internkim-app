package ai.intern.kim.notification;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import androidx.core.app.NotificationCompat;
import androidx.core.app.RemoteInput;

final class ReplyAction {

    private static final String replyScheme = "internkim-notification-reply";

    private ReplyAction() {}

    static NotificationCompat.Action of(Context context, Intent replying, SentNotification sent, String standingTag) {
        Intent replied = new Intent(replying)
            .setData(Uri.fromParts(replyScheme, standingTag, null))
            .putExtra(SentReply.tagExtra, standingTag)
            .putExtra(SentReply.messageIDExtra, sent.messageID)
            .putExtra(SentReply.dataExtra, SentReply.bundleOf(sent.data));
        PendingIntent sending = PendingIntent.getBroadcast(
            context,
            standingTag.hashCode(),
            replied,
            PendingIntent.FLAG_UPDATE_CURRENT | mutableFlag()
        );
        RemoteInput typing = new RemoteInput.Builder(SentReply.typedKey)
            .setLabel(context.getString(R.string.notification_reply_hint))
            .build();
        return new NotificationCompat.Action.Builder(
            context.getApplicationInfo().icon,
            context.getString(R.string.notification_reply_action),
            sending
        )
            .addRemoteInput(typing)
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_REPLY)
            .setShowsUserInterface(false)
            .build();
    }

    private static int mutableFlag() {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0;
    }
}
