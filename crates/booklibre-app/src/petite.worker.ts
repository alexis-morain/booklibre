// Reduces one thumbnail off the main thread: on a phone, decoding a 1600 px
// JPEG and writing it back takes longer than a frame.

import { reduire } from "./petite";

const ici = self as unknown as {
  onmessage: ((e: MessageEvent<{ id: number; bytes: ArrayBuffer }>) => void) | null;
  postMessage(m: { id: number; blob?: Blob; erreur?: string }): void;
};

ici.onmessage = ({ data: { id, bytes } }) => {
  reduire(bytes).then(
    (blob) => ici.postMessage({ id, blob }),
    (e) => ici.postMessage({ id, erreur: String(e) }),
  );
};
