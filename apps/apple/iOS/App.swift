import UIKit
import WebKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate, WKNavigationDelegate {
    var window: UIWindow?
    private var flight: GameViewController?
    private var game: GameViewController? { window?.rootViewController as? GameViewController }

    func scene(
        _ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions
    ) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: scene)
        window.backgroundColor = .black
        self.window = window
        let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? ""
        let note = "Guns Only   •   Build \(build)\n\nDrag to walk. Drag farther to jog. Swipe on the right to look around.\n"
        try? note.write(to: URL.documentsDirectory.appending(path: "Guns Only build.txt"), atomically: true, encoding: .utf8)
        if Game.isDemo || ProcessInfo.processInfo.arguments.contains("--space") {
            fly(storm: false)
        } else {
            apron()
        }
        window.makeKeyAndVisible()
    }

    @objc private func apron() {
        guard let url = Bundle.main.url(forResource: "apron", withExtension: "html") else {
            fly(storm: false)
            return
        }
        game?.leave()
        let web = WKWebView()
        web.navigationDelegate = self
        web.isOpaque = false
        web.backgroundColor = .black
        web.scrollView.isScrollEnabled = false
        web.scrollView.contentInsetAdjustmentBehavior = .never
        let host = UIViewController()
        host.view = web
        window?.rootViewController = host
        web.loadFileURL(url, allowingReadAccessTo: url)
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void) {
        let url = action.request.url
        if url?.scheme == "apron" {
            decisionHandler(.cancel)
            fly(storm: url?.host == "storm")
        } else {
            decisionHandler(url?.isFileURL == true ? .allow : .cancel)
        }
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        if window?.rootViewController?.view === webView { apron() }
    }

    private func fly(storm: Bool) {
        let controller = flight ?? GameViewController()
        if storm { controller.flyStorm() }
        window?.rootViewController = controller
        if flight == nil && !Game.isDemo {
            let button = UIButton(type: .system)
            var style: UIButton.Configuration
            if #available(iOS 26.0, *) {
                style = .glass()
                button.overrideUserInterfaceStyle = .dark
            } else {
                style = .tinted()
                style.background.backgroundColor = UIColor.black.withAlphaComponent(0.46)
            }
            style.image = UIImage(systemName: "airplane.departure")
            style.baseForegroundColor = .white
            button.configuration = style
            button.accessibilityLabel = "Return to the apron"
            button.addTarget(self, action: #selector(apron), for: .touchUpInside)
            button.translatesAutoresizingMaskIntoConstraints = false
            controller.view.addSubview(button)
            let guide = controller.view.safeAreaLayoutGuide
            NSLayoutConstraint.activate([
                button.trailingAnchor.constraint(equalTo: guide.trailingAnchor, constant: -6),
                button.topAnchor.constraint(equalTo: guide.topAnchor, constant: 4),
                button.widthAnchor.constraint(equalToConstant: 44),
                button.heightAnchor.constraint(equalToConstant: 44)
            ])
        }
        flight = controller
        controller.enter()
    }

    func sceneWillResignActive(_ scene: UIScene) { game?.leave() }
    func sceneDidEnterBackground(_ scene: UIScene) { game?.leave() }
    func sceneDidBecomeActive(_ scene: UIScene) { game?.enter() }
}
