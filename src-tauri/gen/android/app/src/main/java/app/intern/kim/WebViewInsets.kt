package app.intern.kim

import android.view.View
import android.view.ViewGroup
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

data class SafeArea(val top: Double, val right: Double, val bottom: Double, val left: Double)

object WebViewInsets {
  private val systemUI = WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()

  var safeArea = SafeArea(0.0, 0.0, 0.0, 0.0)
    private set
  private var isKeyboardOpen = false
  var onSafeAreaChange: ((SafeArea) -> Unit)? = null
  var onKeyboardChange: ((Boolean) -> Unit)? = null

  fun follow(webView: View) {
    ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
      val keyboardIsOpen = insets.isVisible(WindowInsetsCompat.Type.ime())
      makeRoomForKeyboard(view, insets.getInsets(WindowInsetsCompat.Type.ime()).bottom)
      updateKeyboard(keyboardIsOpen)
      updateSafeArea(safeAreaOf(view, insets, keyboardIsOpen))
      ViewCompat.onApplyWindowInsets(view, insets)
    }
  }

  private fun makeRoomForKeyboard(view: View, keyboardHeight: Int) {
    val layout = view.layoutParams
    if (layout !is ViewGroup.MarginLayoutParams || layout.bottomMargin == keyboardHeight) return
    layout.bottomMargin = keyboardHeight
    view.layoutParams = layout
  }

  private fun safeAreaOf(view: View, insets: WindowInsetsCompat, keyboardIsOpen: Boolean): SafeArea {
    val obstruction = insets.getInsets(systemUI)
    val density = view.resources.displayMetrics.density.toDouble()
    val bottom = if (keyboardIsOpen) 0 else obstruction.bottom
    return SafeArea(obstruction.top / density, obstruction.right / density, bottom / density, obstruction.left / density)
  }

  private fun updateKeyboard(isOpen: Boolean) {
    if (isOpen == isKeyboardOpen) return
    isKeyboardOpen = isOpen
    onKeyboardChange?.invoke(isOpen)
  }

  private fun updateSafeArea(next: SafeArea) {
    if (next == safeArea) return
    safeArea = next
    onSafeAreaChange?.invoke(next)
  }
}
