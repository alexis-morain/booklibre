import { useEffect, useState } from "react";
import { cachedThumb, loadThumb } from "./thumbs";

/** La vignette d'une photo, dès qu'elle est lue. */
export function useVignette(src: string | undefined): string | undefined {
  const [vue, setVue] = useState<{ src: string; url: string } | null>(null);
  useEffect(() => {
    if (!src) return;
    let vivant = true;
    loadThumb(src).then(
      (url) => vivant && setVue({ src, url }),
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, [src]);
  if (!src) return undefined;
  return vue?.src === src ? vue.url : cachedThumb(src);
}
