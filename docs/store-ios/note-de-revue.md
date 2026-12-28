# Note de revue, première version iPhone (brouillon)

À coller dans « Notes » d'App Store Connect. Vaut pour une construction **sans** synchro
(`ios-store.sh` sans `--avec-synchro`) ; le bloc de remplacement est à la fin. Refaire le parcours
sur la build envoyée : les libellés cités viennent de `i18n.ts`, relus le 28/12.

```text
WHAT THE APP DOES
Booklibre turns photos into a photo book and exports a print-ready PDF. Composing, editing and exporting are free and work offline. This is the first iPhone version; the Mac version is on the same App Store record.
The user can also have the book printed, bound and delivered, in France only for now. The book is sold by Peecho, a print company in the Netherlands: Peecho takes the payment, prints, delivers and handles refunds. Booklibre prepares the file and receives a margin from Peecho.

PAYMENT: A PHYSICAL GOOD, NOT IN-APP PURCHASE
The purchase is a printed book shipped to an address. Under guideline 3.1.3(e), physical goods must be paid with a method other than in-app purchase. Peecho's checkout page opens inside the app in SFSafariViewController. The app never sees card details. Nothing digital is unlocked: every feature, including the PDF export, works without buying anything.

HOW TO REACH IT
1. Go through or skip the introduction, then tap "Create an album" and pick 60 or more different photos in the system photo picker.
2. Choose a format and a theme, then tap "Compose the album".
3. On the album page, "Edit" changes a spread, "Cover" the cover, and the export button at the top right makes the PDF, which can be shared.
4. Tap "Order". Keep France and pick a binding: the estimated total is shown. If the check reports a problem, fix it first, or try sharper photos.
5. Tap "Prepare my book": the file is written on the iPhone. Then tap "Send and open the payment page": the file is uploaded and Peecho's page opens.

HOW TO TEST WITHOUT PRINTING ANYTHING
Stop on Peecho's page and close it without paying: no charge is made and nothing is printed. The page expires after 24 hours. Please do not pay: a paid order goes to the printer and cannot be cancelled from the app.

PHOTOS
The app uses the system picker (PHPicker) and has no access to the photo library, so it asks for no permission. It works on copies, kept in its own folder and visible in the Files app. Deleting an album deletes the copies made for it.

NETWORK AND PRIVACY
The app contacts our relay, api.booklibre.app, and its file storage at Cloudflare. The app asks the relay which countries are open and for the price. When the user orders, it sends the country, book format, finish, page count, language, spine text if any, and the PDF. Peecho receives the spine text when the checkout page opens, and the PDF once the book is paid for. Name, address, email and phone are typed on Peecho's page. There is no account, no analytics, no advertising and no tracking.
"Report a problem" shows a report the user reads first, then opens a pre-filled GitHub page. Nothing is sent without the user's action.
Privacy policy: https://booklibre.app/privacy/ (in the app: Account, About Booklibre, Privacy).

LICENCE
The app is free and open source (GPL-3.0). Distribution on the App Store is granted by the sole copyright holder (LICENSE-APPSTORE.md in the source repository).
Contact: hello@booklibre.app
```

## Si la synchro entre dans la build

Retirer « There is no account » et ajouter ce bloc. Le relecteur ne reçoit pas le code envoyé par
e-mail : il lui faut un accès de démonstration, qui n'existe pas dans le code de l'app. À régler avant
l'envoi, côté serveur.

```text
OPTIONAL ACCOUNT
Syncing albums between the user's own devices is optional and off until the user signs in with an email address and a one-time code. Everything else works without it. Before the first upload the app asks for consent. The account and its server copies can be deleted in the app: Account, Delete account (guideline 5.1.1(v)).
Demo access: [À COMPLÉTER dans App Store Connect, jamais ici]
```
