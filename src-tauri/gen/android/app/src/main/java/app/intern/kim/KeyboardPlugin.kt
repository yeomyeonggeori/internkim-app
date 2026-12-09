package app.intern.kim

import android.app.Activity
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@TauriPlugin
class KeyboardPlugin(activity: Activity) : Plugin(activity) {
  override fun load(webView: WebView) {
    WebViewInsets.onKeyboardChange = { isOpen -> trigger("change", JSObject().put("isOpen", isOpen)) }
    WebViewInsets.onSafeAreaChange = { safeArea -> trigger("insets", safeAreaObject(safeArea)) }
  }

  @Command
  fun systemInsets(invoke: Invoke) {
    invoke.resolve(safeAreaObject(WebViewInsets.safeArea))
  }

  private fun safeAreaObject(safeArea: SafeArea): JSObject =
    JSObject()
      .put("top", safeArea.top)
      .put("right", safeArea.right)
      .put("bottom", safeArea.bottom)
      .put("left", safeArea.left)
}
