package ai.intern.kim

import android.content.Intent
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
  private val speech: Intent,
  private val invoke: Invoke,
  private val onLevel: Channel,
  private val onWords: Channel,
  private val onEnd: () -> Unit
) : RecognitionListener {
  private var endedUtterances = ""
  private var utterance = ""
  private var isFinishing = false
  private var hasEnded = false

  private val text: String
    get() = listOf(endedUtterances, utterance).filter { it.isNotEmpty() }.joinToString(" ")

  fun start() {
    recognizer.setRecognitionListener(this)
    recognizer.startListening(speech)
  }

  fun finish() {
    isFinishing = true
    recognizer.stopListening()
  }

  fun cancel() = end { invoke.resolve(heard("")) }

  override fun onReadyForSpeech(params: Bundle?) = report(0f)

  override fun onRmsChanged(decibels: Float) =
    report(((decibels - QUIETEST_DECIBELS) / (LOUDEST_DECIBELS - QUIETEST_DECIBELS)).coerceIn(0f, 1f))

  override fun onPartialResults(partialResults: Bundle?) = hear(partialResults)

  override fun onResults(results: Bundle?) {
    hear(results)
    endUtterance()
  }

  override fun onError(error: Int) {
    val heardNothing = error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT
    if (heardNothing) return endUtterance()
    end {
      if (text.isNotEmpty()) invoke.resolve(heard(text))
      else invoke.reject("the phone could not recognize speech (SpeechRecognizer error $error)")
    }
  }

  override fun onBeginningOfSpeech() = Unit
  override fun onBufferReceived(buffer: ByteArray?) = Unit
  override fun onEndOfSpeech() = Unit
  override fun onEvent(eventType: Int, params: Bundle?) = Unit

  private fun hear(results: Bundle?) {
    utterance = bestOf(results) ?: return
    onWords.send(heard(text))
  }

  private fun endUtterance() {
    endedUtterances = text
    utterance = ""
    if (isFinishing) end { invoke.resolve(heard(text)) }
    else recognizer.startListening(speech)
  }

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
