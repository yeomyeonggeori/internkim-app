package ai.intern.kim

import android.Manifest
import android.app.Activity
import android.os.Build
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

private const val LOCAL_NETWORK_PERMISSION = "localNetwork"

@TauriPlugin(permissions = [Permission(strings = [Manifest.permission.ACCESS_LOCAL_NETWORK], alias = LOCAL_NETWORK_PERMISSION)])
class LocalNetworkPlugin(activity: Activity) : Plugin(activity) {
  private val asksForTheLocalNetwork = Build.VERSION.SDK_INT >= Build.VERSION_CODES.CINNAMON_BUN

  @Command
  fun allow(invoke: Invoke) {
    if (!asksForTheLocalNetwork || getPermissionState(LOCAL_NETWORK_PERMISSION) == PermissionState.GRANTED) {
      invoke.resolve()
      return
    }
    requestPermissionForAlias(LOCAL_NETWORK_PERMISSION, invoke, "localNetworkAnswered")
  }

  @PermissionCallback
  private fun localNetworkAnswered(invoke: Invoke) {
    if (getPermissionState(LOCAL_NETWORK_PERMISSION) == PermissionState.GRANTED) invoke.resolve()
    else invoke.reject("local network permission was not granted")
  }
}
