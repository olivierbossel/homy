import { type ReactNode, useMemo, useState } from "react";
import { thumbHashToDataURL } from "thumbhash";
import { useObjectUrl } from "@/components/file-preview";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";

/** The blur of a photo (its ThumbHash, as base64), filling what it is in. */
export function PhotoBlur({ hash }: { hash: string }) {
  const url = useMemo(
    () => thumbHashToDataURL(Uint8Array.from(atob(hash), (c) => c.charCodeAt(0))),
    [hash],
  );
  return (
    <span
      data-testid="photo-blur"
      aria-hidden
      className="absolute inset-0 bg-cover bg-center"
      style={{ backgroundImage: `url(${url})` }}
    />
  );
}

/**
 * A photo that is loading: its blur first, then the photo, which fades in over it. Without a blur
 * (a photo still being processed) `fallback` waits instead. Goes in a `relative` element; give it
 * the photo's id as `key` where another photo can take its place.
 */
export function PhotoPicture({
  blob,
  src,
  hash,
  fallback,
  className,
  onLoad,
  onError,
}: {
  blob?: Blob;
  /** Its address, where the browser can load it by itself (a share link). */
  src?: string;
  hash: string | null | undefined;
  fallback?: ReactNode;
  className?: string;
  onLoad?: (img: HTMLImageElement) => void;
  onError?: () => void;
}) {
  const url = useObjectUrl(blob) ?? src;
  // Here already, such as when scrolling back: nothing to fade.
  const [here] = useState(!!blob);
  const [loaded, setLoaded] = useState(false);
  const blur = useLeaving(loaded ? null : (hash ?? null));
  return (
    <>
      {blur.value && <PhotoBlur hash={blur.value} />}
      {url ? (
        <img
          src={url}
          alt=""
          draggable={false}
          onLoad={(e) => {
            setLoaded(true);
            onLoad?.(e.currentTarget);
          }}
          onError={onError}
          className={cn(
            "relative size-full object-cover",
            className,
            !here &&
              (loaded
                ? "motion-safe:animate-in motion-safe:fade-in motion-safe:animation-duration-200"
                : "opacity-0"),
          )}
        />
      ) : (
        !hash && fallback
      )}
    </>
  );
}
