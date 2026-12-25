import { expect, test } from "vitest";
import { fault } from "./faute";
import { t } from "./i18n";

test("un album en cours de réception dit pourquoi il ne s'ouvre pas", () => {
  const refus = t("synchro.ouvrir.reception");
  expect(fault("Déplacé ?", refus)).toEqual({ quoi: refus, detail: refus });
});

test("toute autre erreur garde la phrase de l'appelant", () => {
  expect(fault("Déplacé ?", new Error("x"))).toEqual({ quoi: "Déplacé ?", detail: "Error: x" });
});
