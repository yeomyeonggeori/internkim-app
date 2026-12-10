package ai.intern.kim

import android.content.Intent
import ai.intern.kim.attendance.AttendanceWidgetPush
import ai.intern.kim.notification.MessagePicture
import ai.intern.kim.notification.ReadNotificationClearing
import ai.intern.kim.notification.SenderNotificationPoster
import ai.intern.kim.notification.SenderPicture
import ai.intern.kim.notification.SentNotification
import app.tauri.notification.NotificationPlugin
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

class SenderNotificationService : FirebaseMessagingService() {
  override fun onNewToken(token: String) {
    NotificationPlugin.instance?.handleNewToken(token)
  }

  override fun onMessageReceived(message: RemoteMessage) {
    if (AttendanceWidgetPush.isFor(message.data)) {
      AttendanceWidgetPush.redrawFromServer(this)
      return
    }
    if (ReadNotificationClearing.isFor(message.data)) {
      ReadNotificationClearing.clear(this, message.data)
      return
    }
    SentNotification.from(message)?.let { sent ->
      SenderNotificationPoster(this, Intent(this, MainActivity::class.java), Intent(this, NotificationReplyReceiver::class.java)).post(sent, SenderPicture.of(this, sent.pictureURL), MessagePicture.of(sent.imageURL))
    }
    NotificationPlugin.instance?.triggerPushMessage(pushData(message))
  }

  private fun pushData(message: RemoteMessage): Map<String, Any> {
    val data = mutableMapOf<String, Any>("data" to message.data, "sentTime" to message.sentTime)
    message.messageId?.let { data["messageId"] = it }
    message.from?.let { data["from"] = it }
    return data
  }
}
