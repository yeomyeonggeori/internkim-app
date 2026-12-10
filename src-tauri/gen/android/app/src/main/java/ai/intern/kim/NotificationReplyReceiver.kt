package ai.intern.kim

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import ai.intern.kim.attendance.PublicToolCall
import ai.intern.kim.notification.ReplyOutcome
import ai.intern.kim.notification.ReplyTarget
import ai.intern.kim.notification.SentReply
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

class NotificationReplyReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val pending = goAsync()
    val appContext = context.applicationContext
    sender.execute {
      try {
        deliver(appContext, intent)
      } finally {
        pending.finish()
      }
    }
  }

  private fun deliver(context: Context, intent: Intent) {
    val reply = SentReply.from(intent)
    if (reply == null) {
      Log.w(logTag, "a reply arrived without the notification it answers")
      return
    }
    if (reply.isBlank()) {
      ReplyOutcome.unanswered(context, Intent(context, MainActivity::class.java), Intent(context, NotificationReplyReceiver::class.java), reply)
      return
    }
    val input = reply.messageSendInput()
    if (input != null && PublicToolCall.succeeds(context, ReplyTarget.sendingTool, input)) {
      ReplyOutcome.sent(context, reply)
    } else {
      ReplyOutcome.notSent(context, Intent(context, MainActivity::class.java), reply)
    }
  }

  private companion object {
    const val logTag = "NotificationReply"
    val sender: ExecutorService = Executors.newSingleThreadExecutor()
  }
}
