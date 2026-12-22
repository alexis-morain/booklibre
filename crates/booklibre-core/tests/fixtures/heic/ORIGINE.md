# `iphone-orientation-6.heic`

Une photo HEIC faite comme un iPhone en écrit : pixels couchés (320 × 240), tag
d'orientation 6 (« tourner de 90° dans le sens horaire »), date de prise de vue et
décalage dans l'EXIF. Elle sert au test de bout en bout du décodeur système sur iOS
(`heic::tests::un_heic_d_iphone_se_lit_en_entier`), qui tourne aussi sur le Mac.

**Licence : CC0-1.0.** Image synthétique, faite pour Booklibre le 22/12/2026 (session
i1), aucune source tierce ; elle ne voyage pas dans l'app, seulement dans les tests.

Fabrication, sur un Mac (Pillow puis `sips`) :

- un dégradé de 320 × 240 (rouge selon x, vert selon y, bleu à 128) avec un carré rouge
  plein de 60 × 40 en haut à gauche, pour lire le sens des pixels ;
- EXIF : `Orientation = 6`, `Make = Apple`, `Model = iPhone 16`,
  `DateTimeOriginal = 2024:07:14 18:42:07`, `OffsetTimeOriginal = +02:00` ;
- JPEG qualité 92, puis `sips -s format heic -s formatOptions 70 source.jpg --out
  iphone-orientation-6.heic` (sips-316, macOS 27.2), qui garde l'EXIF et pose aussi la
  rotation `irot` du conteneur.

2 192 octets. SHA-256 :
`f0fe950eb58b5cf6ac132f7f0c0a1f9fe75113ec1c83e51265b25a7358df5a72`.
