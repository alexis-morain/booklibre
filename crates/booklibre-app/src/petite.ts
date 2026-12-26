// The reduction itself, on its own so the worker carries nothing else.

/** The long side of a small thumbnail: 150 points at three pixels each. */
export const PETITE_PX = 480;

/** The size an image is reduced to, its shape kept, never enlarged. */
export function taillePetite(w: number, h: number): [number, number] {
  const k = Math.min(1, PETITE_PX / Math.max(w, h));
  return [Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k))];
}

export async function reduire(bytes: ArrayBuffer): Promise<Blob> {
  const image = await createImageBitmap(new Blob([bytes], { type: "image/jpeg" }));
  const canvas = new OffscreenCanvas(...taillePetite(image.width, image.height));
  try {
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("no 2d context for a small thumbnail");
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
    return await canvas.convertToBlob({ type: "image/jpeg", quality: 0.85 });
  } finally {
    // Freed now, not when the collector gets to it.
    image.close();
    canvas.width = canvas.height = 0;
  }
}
