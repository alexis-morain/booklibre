// La page de paiement, dans l'app (i6) : Safari la montre par-dessus Booklibre,
// qui n'en lit rien.

import SafariServices
import Tauri
import UIKit

private struct Page: Decodable {
  let url: String
}

/// Tient la réponse jusqu'à la fermeture de la page.
private final class Fermeture: NSObject, SFSafariViewControllerDelegate {
  /// Safari ne retient pas son délégué.
  static var enCours: Fermeture?
  private let invoke: Invoke

  init(_ invoke: Invoke) {
    self.invoke = invoke
  }

  func safariViewControllerDidFinish(_ controller: SFSafariViewController) {
    invoke.resolve()
    Fermeture.enCours = nil
  }
}

extension PhotosIosPlugin {
  /// Montre une page `https` et répond quand la personne la referme.
  @objc public func paiement(_ invoke: Invoke) throws {
    let voulu = try invoke.parseArgs(Page.self)
    guard let url = URL(string: voulu.url), url.scheme == "https" else {
      return invoke.reject("adresse refusée")
    }
    DispatchQueue.main.async {
      guard let ecran = self.manager.viewController, ecran.presentedViewController == nil else {
        return invoke.reject("pas de fenêtre où montrer la page")
      }
      let page = SFSafariViewController(url: url)
      let fermeture = Fermeture(invoke)
      Fermeture.enCours = fermeture
      page.delegate = fermeture
      page.dismissButtonStyle = .close
      // En feuille, un glissement refermerait la page sans prévenir le délégué.
      page.modalPresentationStyle = .fullScreen
      ecran.present(page, animated: true)
    }
  }
}
