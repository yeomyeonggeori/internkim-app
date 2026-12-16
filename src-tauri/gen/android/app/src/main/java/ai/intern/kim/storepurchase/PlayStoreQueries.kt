package ai.intern.kim.storepurchase

import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClient.ProductType
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams
import com.android.billingclient.api.queryProductDetails
import com.android.billingclient.api.queryPurchasesAsync

val PRODUCT_TYPES = listOf(ProductType.SUBS, ProductType.INAPP)

suspend fun productDetails(client: BillingClient, productIDs: List<String>): List<ProductDetails> {
  if (productIDs.isEmpty()) {
    return emptyList()
  }
  return PRODUCT_TYPES.flatMap { type -> productDetailsOfType(client, productIDs, type) }
}

suspend fun ownedPurchases(client: BillingClient, type: String): List<Purchase> {
  val parameters = QueryPurchasesParams.newBuilder().setProductType(type).build()
  val answer = client.queryPurchasesAsync(parameters)
  requireOk(answer.billingResult, "listing the owned $type purchases")
  return answer.purchasesList
}

private suspend fun productDetailsOfType(client: BillingClient, productIDs: List<String>, type: String): List<ProductDetails> {
  val products = productIDs.map { productID ->
    QueryProductDetailsParams.Product.newBuilder().setProductId(productID).setProductType(type).build()
  }
  val parameters = QueryProductDetailsParams.newBuilder().setProductList(products).build()
  val answer = client.queryProductDetails(parameters)
  requireOk(answer.billingResult, "listing the $type products ${productIDs.joinToString()}")
  return answer.productDetailsList.orEmpty()
}
