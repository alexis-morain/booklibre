// Rendre le focus d'où il venait. L'origine se note à l'ouverture du menu
// contextuel (`App::surMenu`), pas au montage d'un panneau qu'il ouvre : à ce
// moment-là le focus est sur l'entrée de menu, qui disparaît avec lui.

export function rendreLeFocus(origine: { isConnected: boolean; focus: () => void } | null): boolean {
  if (!origine?.isConnected) return false;
  origine.focus();
  return true;
}
