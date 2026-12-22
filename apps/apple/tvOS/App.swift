import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {}

/// An app built with the tvOS 27 SDK does not launch without a scene delegate, so there is one.
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    private var game: GameViewController? { window?.rootViewController as? GameViewController }

    func scene(
        _ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions
    ) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: scene)
        window.rootViewController = GameViewController()
        window.makeKeyAndVisible()
        self.window = window
    }

    // Home, Control Center, Siri and the screen saver all pass through here.
    func sceneWillResignActive(_ scene: UIScene) { game?.leave() }
    func sceneDidBecomeActive(_ scene: UIScene) { game?.enter() }
}
