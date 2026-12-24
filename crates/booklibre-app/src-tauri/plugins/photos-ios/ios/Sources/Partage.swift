// La feuille de partage du système et la veille de l'écran (i5) : l'iPhone n'a
// pas de boîte d'enregistrement, un PDF part par ici.

import Tauri
import UIKit

private struct Partage: Decodable {
  let fichier: String
}

private struct Parti: Encodable {
  let parti: Bool
}

private struct Eveil: Decodable {
  let garde: Bool
}

/// Le sursis en arrière-plan. Le système tue une app qui ne le rend pas.
private enum Sursis {
  static var tache = UIBackgroundTaskIdentifier.invalid

  static func demander() {
    tache = UIApplication.shared.beginBackgroundTask(withName: "livre") { rendre() }
  }

  static func rendre() {
    guard tache != .invalid else { return }
    UIApplication.shared.endBackgroundTask(tache)
    tache = .invalid
  }
}

extension PhotosIosPlugin {
  /// Montre la feuille de partage sur un fichier. `parti` est faux quand la
  /// feuille se referme sans que rien ne soit choisi.
  @objc public func partager(_ invoke: Invoke) throws {
    let voulu = try invoke.parseArgs(Partage.self)
    DispatchQueue.main.async {
      guard let ecran = self.manager.viewController, ecran.presentedViewController == nil else {
        return invoke.reject("pas de fenêtre où montrer le partage")
      }
      let feuille = UIActivityViewController(
        activityItems: [URL(fileURLWithPath: voulu.fichier)], applicationActivities: nil)
      // Le système peut rappeler après un premier essai abandonné : une seule
      // réponse part.
      var repondu = false
      feuille.completionWithItemsHandler = { _, fini, _, erreur in
        guard !repondu else { return }
        repondu = true
        if let erreur {
          invoke.reject(erreur.localizedDescription)
        } else {
          invoke.resolve(Parti(parti: fini))
        }
      }
      ecran.present(feuille, animated: true)
    }
  }

  /// Garde l'écran allumé le temps d'un long travail, et demande au système le
  /// sursis qu'il accorde (une trentaine de secondes) si l'app est quittée.
  @objc public func eveil(_ invoke: Invoke) throws {
    let voulu = try invoke.parseArgs(Eveil.self)
    DispatchQueue.main.async {
      UIApplication.shared.isIdleTimerDisabled = voulu.garde
      Sursis.rendre()
      if voulu.garde { Sursis.demander() }
      invoke.resolve()
    }
  }
}
