import StoreKit
import Tauri
import UIKit
import WebKit

class ProductsRequest: Decodable {
    let productIDs: [String]
}

class PurchaseRequest: Decodable {
    let productID: String
    let accountToken: String
}

class FinishRequest: Decodable {
    let transactionID: String
}

struct ListedProduct: Encodable {
    let productID: String
    let displayName: String
    let displayPrice: String
}

struct ProductsAnswer: Encodable {
    let products: [ListedProduct]
}

struct PurchaseAnswer: Encodable {
    let outcome: String
    let transactionID: String?
}

struct UnfinishedAnswer: Encodable {
    let transactionIDs: [String]
}

struct EmptyAnswer: Encodable {}

class StorePurchasePlugin: Plugin {
    private weak var webview: WKWebView?

    @objc public override func load(webview: WKWebView) {
        self.webview = webview
    }

    @objc public func products(_ invoke: Invoke) throws {
        let request = try invoke.parseArgs(ProductsRequest.self)
        Task {
            do {
                let found = try await Product.products(for: request.productIDs)
                let listed = found.map { product in
                    ListedProduct(productID: product.id, displayName: product.displayName, displayPrice: product.displayPrice)
                }
                invoke.resolve(ProductsAnswer(products: listed))
            } catch {
                invoke.reject("the App Store did not list the products: \(error.localizedDescription)")
            }
        }
    }

    @objc public func purchase(_ invoke: Invoke) throws {
        let request = try invoke.parseArgs(PurchaseRequest.self)
        guard let accountToken = UUID(uuidString: request.accountToken) else {
            invoke.reject("the account token \(request.accountToken) is not a UUID")
            return
        }
        Task {
            do {
                guard let product = try await Product.products(for: [request.productID]).first else {
                    invoke.reject("the App Store has no product \(request.productID)")
                    return
                }
                let result = try await product.purchase(options: [.appAccountToken(accountToken)])
                switch result {
                case .success(.verified(let transaction)):
                    invoke.resolve(PurchaseAnswer(outcome: "purchased", transactionID: String(transaction.id)))
                case .success(.unverified(_, let verificationError)):
                    invoke.reject("the App Store could not verify the purchase of \(request.productID): \(verificationError.localizedDescription)")
                case .userCancelled:
                    invoke.resolve(PurchaseAnswer(outcome: "cancelled", transactionID: nil))
                case .pending:
                    invoke.resolve(PurchaseAnswer(outcome: "pending", transactionID: nil))
                @unknown default:
                    invoke.reject("the App Store answered the purchase of \(request.productID) in a way this app does not know")
                }
            } catch {
                invoke.reject("the purchase of \(request.productID) failed: \(error.localizedDescription)")
            }
        }
    }

    @objc public func finish(_ invoke: Invoke) throws {
        let request = try invoke.parseArgs(FinishRequest.self)
        Task {
            for await verification in Transaction.unfinished {
                guard case .verified(let transaction) = verification, String(transaction.id) == request.transactionID else {
                    continue
                }
                await transaction.finish()
                break
            }
            invoke.resolve(EmptyAnswer())
        }
    }

    @objc public func unfinished(_ invoke: Invoke) throws {
        Task {
            var transactionIDs: [String] = []
            for await verification in Transaction.unfinished {
                guard case .verified(let transaction) = verification else {
                    continue
                }
                transactionIDs.append(String(transaction.id))
            }
            invoke.resolve(UnfinishedAnswer(transactionIDs: transactionIDs))
        }
    }

    @objc public func manageSubscriptions(_ invoke: Invoke) throws {
        Task { @MainActor in
            guard let scene = self.webview?.window?.windowScene else {
                invoke.reject("the subscription manager has no window to open in")
                return
            }
            do {
                try await AppStore.showManageSubscriptions(in: scene)
                invoke.resolve(EmptyAnswer())
            } catch {
                invoke.reject("the subscription manager did not open: \(error.localizedDescription)")
            }
        }
    }
}

@_cdecl("init_plugin_store_purchase")
public func initPlugin() -> Plugin {
    return StorePurchasePlugin()
}
