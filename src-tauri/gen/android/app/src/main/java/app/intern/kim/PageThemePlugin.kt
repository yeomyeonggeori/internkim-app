package app.intern.kim

import android.app.Activity
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Color
import android.webkit.WebView
import androidx.core.view.WindowCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

internal object PageBackgroundColors {
  val LIGHT: Int = Color.rgb(0xFF, 0xFF, 0xFF)
  val DARK: Int = Color.rgb(0x09, 0x09, 0x0B)

  fun current(resources: Resources): Int {
    val isDark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    return if (isDark) DARK else LIGHT
  }
}

@InvokeArg
class PageTheme {
  lateinit var background: String
  var isDark: Boolean = false
}

@TauriPlugin
class PageThemePlugin(private val activity: Activity) : Plugin(activity) {
  private var webView: WebView? = null

  override fun load(webView: WebView) {
    this.webView = webView
    activity.runOnUiThread {
      webView.setBackgroundColor(PageBackgroundColors.current(activity.resources))
    }
  }

  @Command
  fun apply(invoke: Invoke) {
    val theme = invoke.parseArgs(PageTheme::class.java)
    val color = try {
      Color.parseColor(theme.background)
    } catch (notAColour: IllegalArgumentException) {
      invoke.reject("background is not a colour: ${theme.background}")
      return
    }
    activity.runOnUiThread {
      val window = activity.window
      webView?.setBackgroundColor(color)
      window.decorView.setBackgroundColor(color)
      window.statusBarColor = color
      window.navigationBarColor = color
      val controller = WindowCompat.getInsetsController(window, window.decorView)
      controller.isAppearanceLightStatusBars = !theme.isDark
      controller.isAppearanceLightNavigationBars = !theme.isDark
      invoke.resolve()
    }
  }
}
