// Le sélecteur de photos de l'iPhone (i3) : le sélecteur du système, puis la
// copie des originaux dans un dossier d'attente. Le Rust nomme et range.

import Network
import PhotosUI
import Tauri
import UIKit
import UniformTypeIdentifiers
import WebKit

struct Demande: Decodable {
  let source: String
  let attente: String
  let progres: Channel
}

struct Progres: Encodable {
  let fait: Int
  let total: Int
}

struct Copiee: Encodable {
  let chemin: String
  let nom: String
}

struct Echec: Encodable {
  let nom: String
  let motif: String
}

struct Choix: Encodable {
  var annule = false
  var photos: [Copiee] = []
  var echecs: [Echec] = []
}

/// Une photo à copier. `lancer` appelle sa suite une fois, sur n'importe quel
/// fil, après avoir copié vers l'adresse que `cible` donne pour l'extension.
struct Source {
  let nom: String
  let lancer:
    (_ cible: @escaping (String) -> URL, _ suite: @escaping (Result<Copiee, Error>) -> Void) ->
      Progress?
}

struct SansImage: LocalizedError {
  var errorDescription: String? { "format-non-lu" }
}

/// La copie d'un choix : quatre photos à la fois, l'ordre du choix gardé, une
/// photo en échec nommée sans arrêter les autres. Tout son état vit sur
/// `file`.
final class Copie {
  private static let enMemeTemps = 4

  private let file = DispatchQueue(label: "fr.morain.colophon.copie")
  private let sources: [Source]
  private let attente: URL
  private let progres: (Progres) -> Void
  private let fin: (Choix) -> Void
  private var suivante = 0
  private var faites = 0
  private var enCours: [Int: Progress] = [:]
  private var rendues: [Int: Result<Copiee, Error>] = [:]
  private var finie = false

  init(
    _ sources: [Source], vers attente: URL, progres: @escaping (Progres) -> Void,
    fin: @escaping (Choix) -> Void
  ) {
    self.sources = sources
    self.attente = attente
    self.progres = progres
    self.fin = fin
  }

  func commencer() {
    file.async {
      self.progres(Progres(fait: 0, total: self.sources.count))
      for _ in 0..<Self.enMemeTemps { self.avancer() }
      self.conclure()
    }
  }

  func annuler() {
    file.async {
      guard !self.finie else { return }
      self.finie = true
      self.enCours.values.forEach { $0.cancel() }
      self.fin(Choix(annule: true))
    }
  }

  private func avancer() {
    guard !finie, suivante < sources.count else { return }
    let rang = suivante
    suivante += 1
    let attente = self.attente
    let p = sources[rang].lancer(
      { ext in
        // Le rang seul : deux `IMG_0001` choisies ensemble ne s'écrasent pas.
        attente.appendingPathComponent("\(rang)").appendingPathExtension(ext)
      },
      { resultat in
        self.file.async {
          guard !self.finie, self.rendues[rang] == nil else { return }
          self.rendues[rang] = resultat
          self.enCours[rang] = nil
          self.faites += 1
          self.progres(Progres(fait: self.faites, total: self.sources.count))
          self.avancer()
          self.conclure()
        }
      })
    if let p { enCours[rang] = p }
  }

  private func conclure() {
    guard !finie, faites == sources.count else { return }
    finie = true
    var choix = Choix()
    for rang in sources.indices {
      switch rendues[rang] {
      case .success(let photo): choix.photos.append(photo)
      case .failure(let e):
        choix.echecs.append(Echec(nom: sources[rang].nom, motif: e.localizedDescription))
      case nil: break
      }
    }
    fin(choix)
  }
}

private struct BarreEtat: Decodable {
  let cachee: Bool
}

private struct Orientation: Decodable {
  let libre: Bool
}

class PhotosIosPlugin: Plugin {
  // Tout ce qui suit ne se touche que sur le fil principal.
  private var invocation: Invoke?
  private var demande: Demande?
  private var copie: Copie?

  @objc public func choisir(_ invoke: Invoke) throws {
    let demande = try invoke.parseArgs(Demande.self)
    DispatchQueue.main.async {
      guard self.invocation == nil else {
        invoke.reject("un choix de photos est déjà en cours")
        return
      }
      guard let ecran = self.manager.viewController else {
        invoke.reject("pas de fenêtre où montrer le sélecteur")
        return
      }
      self.invocation = invoke
      self.demande = demande
      let selecteur =
        demande.source == "fichiers" ? self.selecteurDeFichiers() : self.selecteurDePhotos()
      selecteur.presentationController?.delegate = self
      ecran.present(selecteur, animated: true)
    }
  }

  @objc public func annuler(_ invoke: Invoke) {
    DispatchQueue.main.async {
      self.copie?.annuler()
      invoke.resolve()
    }
  }

  /// Le réseau du moment, pour « Wi-Fi seulement ». Le système répond par une
  /// première mise à jour, puis l'observateur s'arrête.
  @objc public func reseau(_ invoke: Invoke) {
    let vue = NWPathMonitor()
    vue.pathUpdateHandler = { chemin in
      vue.pathUpdateHandler = nil
      vue.cancel()
      let wifi = chemin.usesInterfaceType(.wifi) || chemin.usesInterfaceType(.wiredEthernet)
      invoke.resolve(["wifi": chemin.status == .satisfied && wifi])
    }
    vue.start(queue: DispatchQueue(label: "fr.morain.colophon.reseau"))
  }

  /// La barre d'état passe sur la page quand on feuillette couché.
  ///
  /// Le contrôleur est celui de tao, qui tient déjà ce réglage et redemande
  /// l'apparence ; ni Tauri ni wry n'en offrent la commande.
  @objc public func barreEtat(_ invoke: Invoke) throws {
    let voulu = try invoke.parseArgs(BarreEtat.self)
    DispatchQueue.main.async {
      if let ecran = self.manager.viewController,
        ecran.responds(to: NSSelectorFromString("setPrefersStatusBarHidden:"))
      {
        ecran.setValue(voulu.cachee, forKey: "prefersStatusBarHidden")
      }
      invoke.resolve()
    }
  }

  /// L'app se tient debout ; seul le feuilletage tourne (`libre`).
  ///
  /// `Info.plist` déclare les trois sens, le contrôleur de tao restreint. Son
  /// réglage ne demande la rotation que par une méthode dépréciée : on la
  /// redemande ici, et la scène revient debout si l'iPhone est tenu couché.
  @objc public func orientation(_ invoke: Invoke) throws {
    let voulu = try invoke.parseArgs(Orientation.self)
    DispatchQueue.main.async {
      guard self.orienter(libre: voulu.libre) else {
        return invoke.reject("pas de fenêtre à orienter")
      }
      invoke.resolve()
    }
  }

  /// Debout dès que la fenêtre existe, sans attendre que la page le demande :
  /// lancée iPhone couché, l'app resterait couchée le temps du chargement.
  @objc public override func load(webview: WKWebView) {
    DispatchQueue.main.async {
      if !self.orienter(libre: false) { NSLog("Booklibre : pas de fenêtre à orienter au lancement") }
    }
  }

  private func orienter(libre: Bool) -> Bool {
    let sens: UIInterfaceOrientationMask = libre ? .allButUpsideDown : .portrait
    guard let ecran = manager.viewController,
      ecran.responds(to: NSSelectorFromString("setSupportedInterfaceOrientations:"))
    else { return false }
    ecran.setValue(sens.rawValue, forKey: "supportedInterfaceOrientations")
    ecran.setNeedsUpdateOfSupportedInterfaceOrientations()
    if !libre {
      ecran.view.window?.windowScene?.requestGeometryUpdate(
        .iOS(interfaceOrientations: .portrait)
      ) { NSLog("Booklibre : retour debout refusé, \($0.localizedDescription)") }
    }
    return true
  }

  private func selecteurDePhotos() -> UIViewController {
    // Sans `photoLibrary:` : aucun identifiant de photo ne revient, donc
    // aucun accès à la photothèque n'est en jeu.
    var c = PHPickerConfiguration()
    c.filter = .images
    c.selectionLimit = 0
    c.selection = .ordered
    // `.current` : le fichier tel qu'il est. `.compatible` rendrait un HEIC
    // en JPEG.
    c.preferredAssetRepresentationMode = .current
    let s = PHPickerViewController(configuration: c)
    s.delegate = self
    return s
  }

  private func selecteurDeFichiers() -> UIViewController {
    let s = UIDocumentPickerViewController(forOpeningContentTypes: [.image, .folder])
    s.allowsMultipleSelection = true
    s.delegate = self
    return s
  }

  /// Une seule réponse par choix, quel que soit le chemin qui y mène.
  private func repondre(_ choix: Choix) {
    DispatchQueue.main.async {
      self.invocation?.resolve(choix)
      self.invocation = nil
      self.demande = nil
      self.copie = nil
    }
  }

  private func copier(_ sources: [Source], ensuite: @escaping () -> Void = {}) {
    guard let demande, copie == nil else { return ensuite() }
    guard !sources.isEmpty else {
      ensuite()
      // Un dossier de Fichiers sans image n'est pas un renoncement.
      return repondre(Choix(annule: demande.source != "fichiers"))
    }
    let canal = demande.progres
    let c = Copie(
      sources, vers: URL(fileURLWithPath: demande.attente, isDirectory: true),
      progres: { try? canal.send($0) },
      fin: { choix in
        ensuite()
        self.repondre(choix)
      })
    copie = c
    c.commencer()
  }
}

extension PhotosIosPlugin: UIAdaptivePresentationControllerDelegate {
  /// La feuille glissée vers le bas.
  func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
    if copie == nil { repondre(Choix(annule: true)) }
  }
}

extension PhotosIosPlugin: PHPickerViewControllerDelegate {
  func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
    picker.dismiss(animated: true)
    copier(results.map { Self.source($0.itemProvider) })
  }

  /// Le type de l'original parmi ceux que la photothèque offre : le premier
  /// type d'image, un JPEG seulement s'il n'y a que lui (à côté d'un HEIC ou
  /// d'un RAW, c'est une conversion).
  static func typeOriginal(_ types: [String]) -> UTType? {
    let images = types.compactMap { UTType($0) }.filter { $0.conforms(to: .image) }
    return images.first { !$0.conforms(to: .jpeg) } ?? images.first
  }

  private static func source(_ fournisseur: NSItemProvider) -> Source {
    let propose = fournisseur.suggestedName
    return Source(nom: propose ?? "photo") { cible, suite in
      guard let type = typeOriginal(fournisseur.registeredTypeIdentifiers) else {
        suite(.failure(SansImage()))
        return nil
      }
      return fournisseur.loadFileRepresentation(forTypeIdentifier: type.identifier) { url, erreur in
        // Le fichier rendu disparaît au retour de ce bloc : on copie ici.
        suite(
          Result {
            guard let url else { throw erreur ?? SansImage() }
            let ext =
              url.pathExtension.isEmpty
              ? (type.preferredFilenameExtension ?? "jpg") : url.pathExtension
            let vers = cible(ext)
            try FileManager.default.copyItem(at: url, to: vers)
            let radical = propose ?? url.deletingPathExtension().lastPathComponent
            let nom =
              radical.lowercased().hasSuffix(".\(ext.lowercased())") ? radical : "\(radical).\(ext)"
            return Copiee(chemin: vers.path, nom: nom)
          })
      }
    }
  }
}

extension PhotosIosPlugin: UIDocumentPickerDelegate {
  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    repondre(Choix(annule: true))
  }

  func documentPicker(
    _ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]
  ) {
    // Ouverts jusqu'à la fin de la copie : un dossier choisi l'ouvre pour
    // tout ce qu'il contient.
    let ouverts = urls.filter { $0.startAccessingSecurityScopedResource() }
    DispatchQueue.global(qos: .userInitiated).async {
      let sources = urls.flatMap(Self.images).map(Self.source)
      DispatchQueue.main.async {
        self.copier(sources) { ouverts.forEach { $0.stopAccessingSecurityScopedResource() } }
      }
    }
  }

  /// Les images d'un dossier, sous-dossiers compris, dans l'ordre des
  /// chemins ; un fichier choisi, tel quel.
  static func images(_ url: URL) -> [URL] {
    let cles: [URLResourceKey] = [.isDirectoryKey, .contentTypeKey]
    let dossier = (try? url.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true
    guard dossier else { return [url] }
    let tout = FileManager.default.enumerator(
      at: url, includingPropertiesForKeys: cles, options: [.skipsHiddenFiles])
    return (tout?.compactMap { $0 as? URL } ?? [])
      .filter {
        (try? $0.resourceValues(forKeys: [.contentTypeKey]))?.contentType?.conforms(to: .image)
          == true
      }
      .sorted { $0.path.localizedStandardCompare($1.path) == .orderedAscending }
  }

  private static func source(_ url: URL) -> Source {
    Source(nom: url.lastPathComponent) { cible, suite in
      let coordination = NSFileCoordinator()
      let arret = Progress(totalUnitCount: 1)
      arret.cancellationHandler = { coordination.cancel() }
      DispatchQueue.global(qos: .userInitiated).async {
        // Coordonnée : un fichier d'iCloud Drive se télécharge d'abord.
        var refus: NSError?
        var resultat: Result<Copiee, Error>?
        coordination.coordinate(readingItemAt: url, options: [], error: &refus) { lu in
          resultat = Result {
            let vers = cible(url.pathExtension)
            try FileManager.default.copyItem(at: lu, to: vers)
            return Copiee(chemin: vers.path, nom: url.lastPathComponent)
          }
        }
        suite(resultat ?? .failure(refus ?? SansImage() as Error))
      }
      return arret
    }
  }
}

// `public` : Xcode 27 rend locale, en release seulement, une entrée `@_cdecl`
// qui ne l'est pas, et le Rust ne la trouve plus au lien.
@_cdecl("init_plugin_photos_ios")
public func initPlugin() -> Plugin {
  PhotosIosPlugin()
}
