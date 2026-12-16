package ai.intern.kim.storepurchase

import com.android.billingclient.api.BillingClient.BillingResponseCode
import com.android.billingclient.api.BillingResult

class BillingFailure(message: String) : Exception(message)

fun describe(result: BillingResult): String {
  val detail = result.debugMessage.takeIf { it.isNotBlank() }?.let { ": $it" }.orEmpty()
  return "Google Play answered ${responseCodeName(result.responseCode)} (${result.responseCode})$detail"
}

fun requireOk(result: BillingResult, attempt: String) {
  if (result.responseCode != BillingResponseCode.OK) {
    throw BillingFailure("$attempt failed: ${describe(result)}")
  }
}

private fun responseCodeName(code: Int): String = when (code) {
  BillingResponseCode.FEATURE_NOT_SUPPORTED -> "FEATURE_NOT_SUPPORTED"
  BillingResponseCode.SERVICE_DISCONNECTED -> "SERVICE_DISCONNECTED"
  BillingResponseCode.OK -> "OK"
  BillingResponseCode.USER_CANCELED -> "USER_CANCELED"
  BillingResponseCode.SERVICE_UNAVAILABLE -> "SERVICE_UNAVAILABLE"
  BillingResponseCode.BILLING_UNAVAILABLE -> "BILLING_UNAVAILABLE"
  BillingResponseCode.ITEM_UNAVAILABLE -> "ITEM_UNAVAILABLE"
  BillingResponseCode.DEVELOPER_ERROR -> "DEVELOPER_ERROR"
  BillingResponseCode.ERROR -> "ERROR"
  BillingResponseCode.ITEM_ALREADY_OWNED -> "ITEM_ALREADY_OWNED"
  BillingResponseCode.ITEM_NOT_OWNED -> "ITEM_NOT_OWNED"
  BillingResponseCode.NETWORK_ERROR -> "NETWORK_ERROR"
  else -> "an unknown response"
}
