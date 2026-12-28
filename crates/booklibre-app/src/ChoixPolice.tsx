// Choisir la face d'un texte du livre, dans la liste de l'ordinateur : les
// faces que le moteur sait embarquer dans le PDF, et la raison du refus pour
// les autres. Le moteur la copie à côté de l'album, l'écran la charge, puis
// seulement elle se pose.

import { useEffect, useRef, useState } from "react";
import type { Police } from "./album";
import {
  policeObjetOctets,
  policesDeFamille,
  polices_installees,
  poserPoliceObjet,
  type PoliceOfferte,
} from "./bridge";
import { chargerFacesObjet, faceObjetManque, oublierFaceObjet } from "./font";
import { t } from "./i18n";
import { ListePolices } from "./ListePolices";
import { faceReguliere } from "./police";

export function ChoixPolice({
  police,
  livre,
  onPolice,
}: {
  police?: Police;
  /** Le choix de n'en avoir pas une à soi. */
  livre: { libelle: string; note: string };
  /** Appelé pour un vrai changement ; `null` : comme le livre. */
  onPolice: (p: Police | null) => void;
}) {
  const [polices, setPolices] = useState<PoliceOfferte[] | null>(null);
  const [filtre, setFiltre] = useState("");
  const [panne, setPanne] = useState(false);
  const vivant = useRef(true);
  useEffect(() => {
    vivant.current = true;
    polices_installees().then(
      (p) => vivant.current && setPolices(p),
      () => vivant.current && setPolices([]),
    );
    return () => {
      vivant.current = false;
    };
  }, []);
  // Ce que l'album porte quand la face arrive, pas quand on l'a demandée.
  const courant = useRef({ police, onPolice });
  courant.current = { police, onPolice };
  // Deux choix de suite : seul le dernier se pose.
  const tour = useRef(0);
  const poser = async (choisir: () => Promise<PoliceOfferte | null>) => {
    const moi = ++tour.current;
    setPanne(false);
    try {
      const face = await choisir();
      if (!face) throw new Error("sans face");
      const posee = await poserPoliceObjet(face.rang);
      if (faceObjetManque(posee.fichier)) oublierFaceObjet(posee.fichier);
      await chargerFacesObjet([posee.fichier], policeObjetOctets);
      if (!vivant.current || moi !== tour.current) return;
      if (courant.current.police?.fichier !== posee.fichier) courant.current.onPolice(posee);
    } catch {
      if (vivant.current && moi === tour.current) setPanne(true);
    }
  };
  if (!polices) return <p className="police-note">{t("ajout.police.attente")}</p>;
  const sienne = polices.find((p) => p.postscript === police?.postscript);
  return (
    <>
      {panne && (
        <p role="alert" className="police-panne">
          {t("ajout.police.panne")}
        </p>
      )}
      <ListePolices
        polices={polices}
        projet={{
          ...livre,
          choisi: !police,
          onChoisir: () => {
            tour.current++;
            if (police) onPolice(null);
          },
        }}
        estChoisie={(p, genre) =>
          !!police &&
          (genre === "voix" ? p.famille === sienne?.famille : p.postscript === police.postscript)
        }
        onVoix={(p) => void poser(async () => faceReguliere(await policesDeFamille(p.famille)))}
        onFace={(p) => void poser(async () => p)}
        filtre={filtre}
        onFiltre={setFiltre}
      />
    </>
  );
}
