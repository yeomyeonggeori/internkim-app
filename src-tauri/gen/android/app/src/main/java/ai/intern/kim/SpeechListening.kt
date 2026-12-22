package ai.intern.kim

import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.SpeechRecognizer
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject

private const val QUIETEST_DECIBELS = -2f
private const val LOUDEST_DECIBELS = 10f

class SpeechListening(
  private val recognizer: SpeechRecognizer,
  private val invoke: Invoke,
  private val onLevel: Channel,
  private val onEnd: () -> Unit
) : RecognitionListener {
  private var text = ""
  private var hasEnded = false

  fun finish() = recognizer.stopListening()

  fun cancel() = end { invoke.resolve(heard("")) }

  override fun onReadyForSpeech(params: Bundle?) = report(0f)

  override fun onRmsChanged(decibels: Float) =
    report(((decibels - QUIETEST_DECIBELS) / (LOUDEST_DECIBELS - QUIETEST_DECIBELS)).coerceIn(0f, 1f))

  override fun onPartialResults(partialResults: Bundle?) {
    text = bestOf(partialResults) ?: text
  }

  override fun onResults(results: Bundle?) {
    text = bestOf(results) ?: text
    end { invoke.resolve(heard(text)) }
  }

  override fun onError(error: Int) {
    val heardNothing = error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT
    end {
      if (text.isNotEmpty() || heardNothing) invoke.resolve(heard(text))
      else invoke.reject("the phone could not recognize speech (SpeechRecognizer error $error)")
    }
  }

  override fun onBeginningOfSpeech() = Unit
  override fun onBufferReceived(buffer: ByteArray?) = Unit
  override fun onEndOfSpeech() = Unit
  override fun onEvent(eventType: Int, params: Bundle?) = Unit

  private fun end(answer: () -> Unit) {
    if (hasEnded) return
    hasEnded = true
    recognizer.destroy()
    onEnd()
    answer()
  }

  private fun report(level: Float) = onLevel.send(JSObject().apply { put("level", level.toDouble()) })

  private fun heard(text: String): JSObject = JSObject().apply { put("text", text) }

  private fun bestOf(results: Bundle?): String? =
    results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.takeIf { it.isNotEmpty() }
}
