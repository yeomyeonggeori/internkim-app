package ai.intern.kim.notification;

import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.os.Build;
import androidx.annotation.Nullable;
import androidx.core.app.NotificationCompat;
import androidx.core.app.NotificationManagerCompat;
import androidx.core.app.Person;
import androidx.core.content.pm.ShortcutInfoCompat;
import androidx.core.content.pm.ShortcutManagerCompat;
import androidx.core.graphics.drawable.IconCompat;

public final class SenderNotificationPoster {

    static final String channelID = "internkim";

    private final Context context;
    private final Intent opening;
    private final Intent replying;

    public SenderNotificationPoster(Context context, Intent opening, Intent replying) {
        this.context = context;
        this.opening = opening;
        this.replying = replying;
    }

    public void post(SentNotification sent, Bitmap picture, @Nullable Bitmap messagePicture) {
        show(sent, picture, messagePicture, false);
    }

    public void restore(SentNotification sent, Bitmap picture, @Nullable Bitmap messagePicture) {
        show(sent, picture, messagePicture, true);
    }

    private void show(SentNotification sent, Bitmap picture, @Nullable Bitmap messagePicture, boolean quietly) {
        ensureChannel();
        IconCompat icon = IconCompat.createWithBitmap(picture);
        String senderKey = sent.senderKey();
        Person sender = new Person.Builder().setName(sent.nameShown()).setIcon(icon).setKey(senderKey).build();
        String standingTag = sent.tag.isEmpty() ? sent.messageID : sent.tag;

        ShortcutManagerCompat.pushDynamicShortcut(
            context,
            new ShortcutInfoCompat.Builder(context, senderKey)
                .setLongLived(true)
                .setShortLabel(sent.nameShown())
                .setIcon(icon)
                .setPerson(sender)
                .setIntent(new Intent(opening).setAction(Intent.ACTION_VIEW))
                .build()
        );

        NotificationCompat.Builder builder = new NotificationCompat.Builder(context, channelID)
            .setSmallIcon(context.getApplicationInfo().icon)
            .setContentTitle(sent.nameShown())
            .setContentText(sent.textShown())
            .setShortcutId(senderKey)
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setOnlyAlertOnce(quietly)
            .setContentIntent(ConversationOpening.of(context, opening, sent.messageID, sent.data, standingTag));

        if (ReplyTarget.from(sent.data) != null) builder.addAction(ReplyAction.of(context, replying, sent, standingTag));

        if (messagePicture == null) {
            builder.setStyle(messagingStyle(sent, sender));
        } else {
            builder.setLargeIcon(picture).setStyle(pictureStyle(sent, messagePicture));
        }

        if (NotificationManagerCompat.from(context).areNotificationsEnabled()) {
            NotificationManagerCompat.from(context).notify(standingTag, 0, builder.build());
        }
    }

    private static NotificationCompat.MessagingStyle messagingStyle(SentNotification sent, Person sender) {
        return new NotificationCompat.MessagingStyle(sender).addMessage(sent.textShown(), System.currentTimeMillis(), sender);
    }

    private static NotificationCompat.BigPictureStyle pictureStyle(SentNotification sent, Bitmap messagePicture) {
        return new NotificationCompat.BigPictureStyle().bigPicture(messagePicture).setSummaryText(sent.textShown());
    }

    private void ensureChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return;
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (manager.getNotificationChannel(channelID) != null) return;
        manager.createNotificationChannel(
            new NotificationChannel(channelID, context.getString(R.string.notification_channel_name), NotificationManager.IMPORTANCE_HIGH)
        );
    }
}
