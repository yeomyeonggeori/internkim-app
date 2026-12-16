package ai.intern.kim.storepurchase

import android.content.Context
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.PurchasesUpdatedListener
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

class PurchaseUpdate(val result: BillingResult, val purchases: List<Purchase>)

class PlayBillingConnection(context: Context) {
  private val connecting = Mutex()
  private var awaitedUpdate: CompletableDeferred<PurchaseUpdate>? = null

  private val listener = PurchasesUpdatedListener { result, purchases ->
    val waiting = awaitedUpdate ?: return@PurchasesUpdatedListener
    awaitedUpdate = null
    waiting.complete(PurchaseUpdate(result, purchases.orEmpty()))
  }

  private val client: BillingClient = BillingClient.newBuilder(context)
    .setListener(listener)
    .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
    .enableAutoServiceReconnection()
    .build()

  suspend fun connected(): BillingClient {
    connecting.withLock {
      if (client.isReady) {
        return client
      }
      val setup = startConnection()
      if (setup.responseCode != BillingClient.BillingResponseCode.OK) {
        throw BillingFailure("Google Play billing did not connect: ${describe(setup)}")
      }
      return client
    }
  }

  fun awaitNextUpdate(): CompletableDeferred<PurchaseUpdate> {
    if (awaitedUpdate != null) {
      throw BillingFailure("another Google Play purchase is still open")
    }
    val update = CompletableDeferred<PurchaseUpdate>()
    awaitedUpdate = update
    return update
  }

  fun abandonUpdate(update: CompletableDeferred<PurchaseUpdate>) {
    if (awaitedUpdate === update) {
      awaitedUpdate = null
    }
  }

  private suspend fun startConnection(): BillingResult {
    val setup = CompletableDeferred<BillingResult>()
    client.startConnection(object : BillingClientStateListener {
      override fun onBillingSetupFinished(result: BillingResult) {
        setup.complete(result)
      }

      override fun onBillingServiceDisconnected() {
        setup.complete(
          BillingResult.newBuilder()
            .setResponseCode(BillingClient.BillingResponseCode.SERVICE_DISCONNECTED)
            .setDebugMessage("the billing service disconnected while connecting")
            .build()
        )
      }
    })
    return setup.await()
  }
}
