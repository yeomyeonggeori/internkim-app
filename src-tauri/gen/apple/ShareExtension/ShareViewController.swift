import SwiftUI
import UIKit

final class ShareViewController: UIViewController {
    private var flow: ShareFlow?

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .clear
        let flow = ShareFlow(context: extensionContext, credential: AttendanceWidgetStore.credential())
        self.flow = flow
        embed(UIHostingController(rootView: ShareRootView(flow: flow)))
        flow.start()
    }

    override func viewIsAppearing(_ animated: Bool) {
        super.viewIsAppearing(animated)
        clearSystemContainer()
    }

    private func clearSystemContainer() {
        var container = view.superview
        while let current = container, !(current is UIWindow) {
            current.backgroundColor = .clear
            current.isOpaque = false
            container = current.superview
        }
    }

    private func embed(_ hosting: UIHostingController<ShareRootView>) {
        hosting.view.backgroundColor = .clear
        addChild(hosting)
        view.addSubview(hosting.view)
        hosting.view.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            hosting.view.topAnchor.constraint(equalTo: view.topAnchor),
            hosting.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            hosting.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            hosting.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        hosting.didMove(toParent: self)
    }
}
