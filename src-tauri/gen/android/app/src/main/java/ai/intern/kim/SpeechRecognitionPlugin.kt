package ai.intern.kim

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

private const val MICROPHONE_PERMISSION = "microphone"

@InvokeArg
class ListenRequest {
  lateinit var language: String
  lateinit var onLevel: Channel
}

@TauriPlugin(permissions = [Permission(strings = [Manifest.permission.RECORD_AUDIO], alias = MICROPHONE_PERMISSION)])
class SpeechRecognitionPlugin(private val activity: Activity) : Plugin(activity) {
  private var listening: SpeechListening? = null

  @Command
  fun listen(invoke: Invoke) {
    if (getPermissionState(MICROPHONE_PERMISSION) != PermissionState.GRANTED) {
      requestPermissionForAlias(MICROPHONE_PERMISSION, invoke, "microphonePermissionAnswered")
      return
    }
    activity.runOnUiThread { start(invoke) }
  }

  @PermissionCallback
  private fun microphonePermissionAnswered(invoke: Invoke) {
    if (getPermissionState(MICROPHONE_PERMISSION) != PermissionState.GRANTED) {
      invoke.reject("the app may not use the microphone on this phone")
      return
    }
    activity.runOnUiThread { start(invoke) }
  }

  @Command
  fun finish(invoke: Invoke) = activity.runOnUiThread {
    listening?.finish()
    invoke.resolve()
  }

  @Command
  fun cancel(invoke: Invoke) = activity.runOnUiThread {
    listening?.cancel()
    invoke.resolve()
  }

  private fun start(invoke: Invoke) {
    listening?.cancel()
    if (!SpeechRecognizer.isRecognitionAvailable(activity)) {
      invoke.reject("this phone has no speech recognition")
      return
    }
    val request = invoke.parseArgs(ListenRequest::class.java)
    val recognizer = SpeechRecognizer.createSpeechRecognizer(activity)
    val started = SpeechListening(recognizer, invoke, request.onLevel) { listening = null }
    listening = started
    recognizer.setRecognitionListener(started)
    recognizer.startListening(speechIn(request.language))
  }

  private fun speechIn(language: String): Intent =
    Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
      .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
      .putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
      .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
}
