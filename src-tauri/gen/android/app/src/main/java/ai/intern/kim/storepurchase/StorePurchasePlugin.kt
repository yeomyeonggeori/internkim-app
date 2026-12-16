package ai.intern.kim.storepurchase

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClient.ProductType
import com.android.billingclient.api.ConsumeParams
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.Purchase.PurchaseState
import com.android.billingclient.api.acknowledgePurchase
import com.android.billingclient.api.consumePurchase
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

private const val SUBSCRIPTIONS_ADDRESS = "https://play.google.com/store/account/subscriptions?package=ai.intern.kim"

@InvokeArg
class ProductsRequest {
  lateinit var productIDs: List<String>
}

@InvokeArg
class PurchaseRequest {
  lateinit var productID: String
  lateinit var accountToken: String
}

@InvokeArg
class FinishRequest {
  lateinit var transactionID: String
}

@TauriPlugin
class StorePurchasePlugin(private val activity: Activity) : Plugin(activity) {
  private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
  private val billing by lazy { PlayBillingConnection(activity.applicationContext) }
  private val purchaseFlow by lazy { PurchaseFlow(activity, billing) }

  @Command
  fun products(invoke: Invoke) {
    val request = invoke.parseArgs(ProductsRequest::class.java)
    answer(invoke) { listedProducts(request.productIDs) }
  }

  @Command
  fun purchase(invoke: Invoke) {
    val request = invoke.parseArgs(PurchaseRequest::class.java)
    answer(invoke) { purchaseFlow.purchase(request.productID, request.accountToken) }
  }

  @Command
  fun finish(invoke: Invoke) {
    val request = invoke.parseArgs(FinishRequest::class.java)
    answer(invoke) {
      finishPurchase(request.transactionID)
      JSObject()
    }
  }

  @Command
  fun unfinished(invoke: Invoke) {
    answer(invoke) { unfinishedPurchases() }
  }

  @Command
  fun manageSubscriptions(invoke: Invoke) {
    val opening = Intent(Intent.ACTION_VIEW, Uri.parse(SUBSCRIPTIONS_ADDRESS))
    activity.runOnUiThread {
      try {
        activity.startActivity(opening)
        invoke.resolve(JSObject())
      } catch (noViewer: ActivityNotFoundException) {
        invoke.reject("no app on this phone can open the Google Play subscriptions page", noViewer)
      }
    }
  }

  private fun answer(invoke: Invoke, work: suspend () -> JSObject) {
    scope.launch {
      try {
        invoke.resolve(work())
      } catch (failure: BillingFailure) {
        invoke.reject(failure.message)
      }
    }
  }

  private suspend fun listedProducts(productIDs: List<String>): JSObject {
    val listed = productDetails(billing.connected(), productIDs).mapNotNull { details ->
      val offer = chosenOffer(details) ?: return@mapNotNull null
      JSObject()
        .put("productID", details.productId)
        .put("displayName", details.name)
        .put("displayPrice", offer.displayPrice)
    }
    return JSObject().put("products", JSArray(listed))
  }

  private suspend fun finishPurchase(transactionID: String) {
    val client = billing.connected()
    val oneTime = ownedPurchase(client, ProductType.INAPP, transactionID)
    if (oneTime != null) {
      consume(client, oneTime)
      return
    }
    val subscription = ownedPurchase(client, ProductType.SUBS, transactionID) ?: return
    if (subscription.isAcknowledged) {
      return
    }
    acknowledge(client, subscription)
  }

  private suspend fun ownedPurchase(client: BillingClient, type: String, transactionID: String): Purchase? =
    ownedPurchases(client, type).firstOrNull { purchase -> purchase.purchaseToken == transactionID }

  private suspend fun consume(client: BillingClient, purchase: Purchase) {
    val parameters = ConsumeParams.newBuilder().setPurchaseToken(purchase.purchaseToken).build()
    requireOk(client.consumePurchase(parameters).billingResult, "consuming ${purchase.products.joinToString()}")
  }

  private suspend fun acknowledge(client: BillingClient, purchase: Purchase) {
    val parameters = AcknowledgePurchaseParams.newBuilder().setPurchaseToken(purchase.purchaseToken).build()
    requireOk(client.acknowledgePurchase(parameters), "acknowledging ${purchase.products.joinToString()}")
  }

  private suspend fun unfinishedPurchases(): JSObject {
    val client = billing.connected()
    val oneTime = ownedPurchases(client, ProductType.INAPP).filter { purchase -> purchase.purchaseState == PurchaseState.PURCHASED }
    val subscriptions = ownedPurchases(client, ProductType.SUBS).filter { purchase ->
      purchase.purchaseState == PurchaseState.PURCHASED && !purchase.isAcknowledged
    }
    val listed = (oneTime + subscriptions).map { purchase ->
      JSObject()
        .put("transactionID", purchase.purchaseToken)
        .put("productID", purchase.products.firstOrNull())
    }
    return JSObject().put("purchases", JSArray(listed))
  }
}
