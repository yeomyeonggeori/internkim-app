package ai.intern.kim.storepurchase

import android.app.Activity
import app.tauri.plugin.JSObject
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClient.BillingResponseCode
import com.android.billingclient.api.BillingClient.ProductType
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingFlowParams.ProductDetailsParams
import com.android.billingclient.api.BillingFlowParams.ProductDetailsParams.SubscriptionProductReplacementParams
import com.android.billingclient.api.BillingFlowParams.SubscriptionUpdateParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.Purchase.PurchaseState

private const val SEAT_SUBSCRIPTION_PREFIX = "ai.intern.kim.seats."

private class ReplacedSubscription(val productID: String, val purchaseToken: String)

class PurchaseFlow(private val activity: Activity, private val billing: PlayBillingConnection) {
  suspend fun purchase(productID: String, accountToken: String): JSObject {
    val client = billing.connected()
    val details = productDetails(client, listOf(productID)).firstOrNull()
      ?: throw BillingFailure("Google Play has no product $productID")
    val offer = chosenOffer(details) ?: throw BillingFailure("Google Play lists no offer for $productID")
    val subscriptions = openSubscriptions(client, details)
    if (subscriptions.any { owned -> productID in owned.products && !wasBoughtFor(owned, accountToken) }) {
      return outcomeAnswer("held_by_another_company", null)
    }
    val parameters = flowParameters(details, offer, accountToken, replacedSubscription(subscriptions, productID, accountToken))
    val update = billing.awaitNextUpdate()
    val launched = client.launchBillingFlow(activity, parameters)
    if (launched.responseCode != BillingResponseCode.OK) {
      billing.abandonUpdate(update)
      return outcome(productID, launched, emptyList())
    }
    val settled = update.await()
    return outcome(productID, settled.result, settled.purchases)
  }

  private suspend fun openSubscriptions(client: BillingClient, details: ProductDetails): List<Purchase> {
    if (details.productType != ProductType.SUBS) {
      return emptyList()
    }
    return ownedPurchases(client, ProductType.SUBS).filter { owned -> owned.purchaseState == PurchaseState.PURCHASED }
  }

  private fun wasBoughtFor(owned: Purchase, accountToken: String): Boolean =
    owned.accountIdentifiers?.obfuscatedAccountId.equals(accountToken, ignoreCase = true)

  private fun replacedSubscription(subscriptions: List<Purchase>, productID: String, accountToken: String): ReplacedSubscription? {
    for (owned in subscriptions.filter { subscription -> wasBoughtFor(subscription, accountToken) }) {
      val seatProduct = owned.products.firstOrNull { product ->
        product.startsWith(SEAT_SUBSCRIPTION_PREFIX) && product != productID
      } ?: continue
      return ReplacedSubscription(seatProduct, owned.purchaseToken)
    }
    return null
  }

  private fun flowParameters(
    details: ProductDetails,
    offer: ChosenOffer,
    accountToken: String,
    replaced: ReplacedSubscription?,
  ): BillingFlowParams {
    val product = ProductDetailsParams.newBuilder().setProductDetails(details)
    offer.offerToken?.let { token -> product.setOfferToken(token) }
    val flow = BillingFlowParams.newBuilder().setObfuscatedAccountId(accountToken)
    if (replaced != null) {
      product.setSubscriptionProductReplacementParams(replacementOf(replaced))
      flow.setSubscriptionUpdateParams(SubscriptionUpdateParams.newBuilder().setOldPurchaseToken(replaced.purchaseToken).build())
    }
    return flow.setProductDetailsParamsList(listOf(product.build())).build()
  }

  private fun replacementOf(replaced: ReplacedSubscription): SubscriptionProductReplacementParams =
    SubscriptionProductReplacementParams.newBuilder()
      .setOldProductId(replaced.productID)
      .setReplacementMode(SubscriptionProductReplacementParams.ReplacementMode.CHARGE_PRORATED_PRICE)
      .build()

  private fun outcome(productID: String, result: BillingResult, purchases: List<Purchase>): JSObject {
    if (result.responseCode == BillingResponseCode.USER_CANCELED) {
      return outcomeAnswer("cancelled", null)
    }
    requireOk(result, "the purchase of $productID")
    val purchase = purchases.firstOrNull { candidate -> productID in candidate.products }
      ?: throw BillingFailure("Google Play finished the purchase of $productID without returning it")
    return when (purchase.purchaseState) {
      PurchaseState.PURCHASED -> outcomeAnswer("purchased", purchase.purchaseToken)
      PurchaseState.PENDING -> outcomeAnswer("pending", null)
      else -> throw BillingFailure("Google Play returned the purchase of $productID in state ${purchase.purchaseState}")
    }
  }

  private fun outcomeAnswer(outcome: String, transactionID: String?): JSObject {
    val answer = JSObject().put("outcome", outcome)
    if (transactionID != null) {
      answer.put("transactionID", transactionID)
    }
    return answer
  }
}
