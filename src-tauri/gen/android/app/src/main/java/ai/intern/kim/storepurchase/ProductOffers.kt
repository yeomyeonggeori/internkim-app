package ai.intern.kim.storepurchase

import com.android.billingclient.api.BillingClient.ProductType
import com.android.billingclient.api.ProductDetails

class ChosenOffer(val displayPrice: String, val offerToken: String?)

fun chosenOffer(details: ProductDetails): ChosenOffer? {
  if (details.productType == ProductType.SUBS) {
    return basePlanOffer(details)
  }
  return oneTimeOffer(details)
}

private fun basePlanOffer(details: ProductDetails): ChosenOffer? {
  val basePlan = details.subscriptionOfferDetails?.firstOrNull { offer -> offer.offerId == null } ?: return null
  val firstPhase = basePlan.pricingPhases.pricingPhaseList.firstOrNull() ?: return null
  return ChosenOffer(firstPhase.formattedPrice, basePlan.offerToken)
}

private fun oneTimeOffer(details: ProductDetails): ChosenOffer? {
  val offer = details.oneTimePurchaseOfferDetails ?: return null
  return ChosenOffer(offer.formattedPrice, offer.offerToken)
}
