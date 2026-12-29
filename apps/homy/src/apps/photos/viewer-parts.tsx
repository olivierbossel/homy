import { ChevronLeft, ChevronRight, Loader2, type LucideIcon } from "lucide-react";
import {
  type ComponentProps,
  type CSSProperties,
  type ReactNode,
  type TouchEvent,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { useMedia } from "@/lib/media";
import { cn } from "@/lib/utils";

/** What the viewer of the members and the one of visitors have in common. */

/** A photo in the frame, whoever looks at it. */
interface Framed {
  id: string;
  width?: number | null;
  height?: number | null;
}

/** How far a finger takes the photo down to close it, or aside for another one. */
const CLOSE_AT = 100;
const TURN_AT = 60;
/** How long one photo takes to give its place to another, in ms: `--move-in`, and a frame or two. */
const TURN_MS = 340;

/** Going from one photo to another, by a button, an arrow or a finger. */
export function usePager(index: number | null, total: number, onIndex: (i: number) => void) {
  // A finger already moves the photo: the next one follows it, from the edge of the frame.
  const [swiped, setSwiped] = useState(false);
  const has = (d: number) => index != null && index + d >= 0 && index + d < total;
  return {
    swiped,
    has,
    go: (d: number, bySwipe = false) => {
      if (index == null || !has(d)) return;
      setSwiped(bySwipe);
      onIndex(index + d);
    },
  };
}

/**
 * The photo in its frame, as large as the window lets it be, with the buttons to the previous and
 * the next one, and `children` over it. A click beside it or a swipe down closes it.
 */
export function PhotoStage<T extends Framed>({
  photo,
  index,
  total,
  pager,
  onClose,
  render,
  children,
}: {
  photo: T | undefined;
  index: number | null;
  total: number;
  pager: ReturnType<typeof usePager>;
  onClose: () => void;
  /** What fills the frame. `onMeasure` tells the ratio the file really has. */
  render: (photo: T | undefined, leaving: boolean, onMeasure: (ratio: number) => void) => ReactNode;
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  // The size the file really has, for photos whose size Homy doesn't know.
  const [real, setReal] = useState<Record<string, number>>({});
  const ratioOf = (p?: T) =>
    p?.width && p.height ? p.width / p.height : ((p && real[p.id]) ?? 4 / 3);
  const ratio = ratioOf(photo);
  const turn = useTurn(photo, index);
  // Always in the same order, whichever leaves: an element that changes place in the page would
  // start its motion again, and stop its video.
  const layers = turn.leaving
    ? [turn.leaving, photo].sort((a, b) => (a?.id ?? "").localeCompare(b?.id ?? ""))
    : [photo];
  const frame = useRef<HTMLDivElement>(null);
  const swipe = useSwipe(frame, { onClose, onTurn: (d) => pager.go(d, true), has: pager.has });
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions lint/a11y/useKeyWithClickEvents: the backdrop; Esc is its keyboard path
    <div
      data-testid="photo-backdrop"
      className="min-w-0 flex-1 touch-pinch-zoom md:p-6"
      onClick={(e) => {
        // Beside the photo, not on it.
        if (!frame.current?.contains(e.target as Node)) onClose();
      }}
      {...swipe}
    >
      <div className="@container-[size] grid size-full place-items-center">
        <div
          ref={frame}
          data-testid="photo-frame"
          data-turning={turn.leaving ? "" : undefined}
          className="photo-frame relative isolate overflow-hidden bg-white/5 md:rounded-2xl"
          style={
            {
              ...sized(ratio),
              "--turn": turn.way,
              "--turn-by": pager.swiped ? "100cqw" : "4rem",
            } as CSSProperties
          }
        >
          {layers.map((p) => {
            const leaving = !!p && p === turn.leaving;
            return (
              <div
                // The same element while it shows and while it leaves: it moves on from where it is.
                key={p?.id ?? "waiting"}
                data-testid="photo-layer"
                data-leaving={leaving || undefined}
                data-entering={(!leaving && !!turn.leaving) || undefined}
                inert={leaving}
                className="photo-layer moves"
                style={sized(ratioOf(p))}
              >
                {render(p, leaving, (r) => p && setReal((all) => ({ ...all, [p.id]: r })))}
              </div>
            );
          })}
          {index != null && index > 0 && (
            <OverPhoto
              icon={ChevronLeft}
              label={t("photos.previous")}
              className="absolute top-1/2 left-3 -translate-y-1/2"
              onClick={() => pager.go(-1)}
            />
          )}
          {index != null && index < total - 1 && (
            <OverPhoto
              icon={ChevronRight}
              label={t("photos.next")}
              className="absolute top-1/2 right-3 -translate-y-1/2"
              onClick={() => pager.go(1)}
            />
          )}
          {children}
        </div>
      </div>
    </div>
  );
}

/** As large as the window lets a photo of this shape be. */
const sized = (ratio: number): CSSProperties => ({
  width: `min(100cqw, 100cqh * ${ratio})`,
  height: `min(100cqh, 100cqw / ${ratio})`,
});

/**
 * The photo that gives its place to another one, for as long as that takes, and which way: 1 to the
 * next, -1 to the previous, 0 when the photo changed in its place (the one before was deleted).
 * Nothing leaves when the viewer opens or closes, nor with reduced motion.
 */
function useTurn<T extends Framed>(photo: T | undefined, index: number | null) {
  const still = useMedia("(prefers-reduced-motion: reduce)");
  const [seen, setSeen] = useState({ photo, index });
  const [turn, setTurn] = useState<{ leaving: T | null; way: number }>({
    leaving: null,
    way: 0,
  });
  if (photo !== seen.photo || index !== seen.index) {
    setSeen({ photo, index });
    if (index == null || seen.index == null) setTurn({ leaving: null, way: 0 });
    else if (seen.photo && photo?.id !== seen.photo.id)
      setTurn({ leaving: seen.photo, way: Math.sign(index - seen.index) });
    // Back before it was gone.
    else if (photo && photo.id === turn.leaving?.id) setTurn({ leaving: null, way: 0 });
  }
  const { leaving } = turn;
  useEffect(() => {
    if (!leaving) return;
    const timer = setTimeout(() => setTurn((now) => ({ ...now, leaving: null })), TURN_MS);
    return () => clearTimeout(timer);
  }, [leaving]);
  return still ? { leaving: null, way: 0 } : turn;
}

export const Waiting = () => (
  <div className="absolute inset-0 grid place-items-center text-white">
    <Loader2 className="size-6 animate-spin opacity-60" />
  </div>
);

/** A round button on the photo, readable on any picture. */
export function OverPhoto({
  icon: Icon,
  label,
  className,
  ...props
}: { icon: LucideIcon; label: string } & Omit<ComponentProps<typeof Button>, "children">) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          variant="ghost"
          size="icon"
          aria-label={label}
          className={cn(
            "rounded-full bg-black/45 text-white backdrop-blur-sm hover:bg-black/65 hover:text-white aria-pressed:bg-white aria-pressed:text-black",
            className,
          )}
          {...props}
        >
          <Icon />
        </Button>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

/**
 * The photo follows a finger: down closes it, left and right turn to the next and the previous one,
 * which comes in from that side (`photo-layer`). Not far enough, it goes back to its place.
 */
function useSwipe(
  frame: React.RefObject<HTMLElement | null>,
  {
    onClose,
    onTurn,
    has,
  }: { onClose: () => void; onTurn: (d: 1 | -1) => void; has: (d: 1 | -1) => boolean },
) {
  const from = useRef<{ x: number; y: number; at: number; way?: "down" | "aside" } | null>(null);
  const put = (x: number, y: number, back = false) => {
    const el = frame.current;
    if (!el) return;
    el.classList.toggle("moves", back);
    el.style.translate = x || y ? `${x}px ${y}px` : "";
    el.style.opacity = y ? String(Math.max(0.4, 1 - y / 600)) : "";
  };
  const cancel = () => {
    if (from.current?.way) put(0, 0, true);
    from.current = null;
  };
  const turn = (d: 1 | -1) => {
    from.current = null;
    onTurn(d);
    // The frame comes back while one photo pushes the other out of it.
    put(0, 0, true);
  };
  return {
    onTouchStart: (e: TouchEvent) => {
      const one = e.touches[0];
      // Two fingers zoom, and one moves around a zoomed page.
      if (!one || e.touches.length > 1 || (window.visualViewport?.scale ?? 1) > 1.01)
        return cancel();
      // The controls of a video are at its foot.
      const el = e.target as HTMLElement;
      if (el.tagName === "VIDEO" && one.clientY > el.getBoundingClientRect().bottom - 72) return;
      from.current = { x: one.clientX, y: one.clientY, at: e.timeStamp };
    },
    onTouchMove: (e: TouchEvent) => {
      const one = e.touches[0];
      const start = from.current;
      if (!start || !one) return;
      const [x, y] = [one.clientX - start.x, one.clientY - start.y];
      // The first few pixels say which way it goes, for good.
      if (!start.way && Math.max(Math.abs(x), Math.abs(y)) > 8)
        start.way = Math.abs(x) > Math.abs(y) ? "aside" : "down";
      if (start.way === "down") put(0, Math.max(0, y));
      // It resists where there is no other photo.
      if (start.way === "aside") put(has(x < 0 ? 1 : -1) ? x : x / 4, 0);
    },
    onTouchEnd: (e: TouchEvent) => {
      const one = e.changedTouches[0];
      const start = from.current;
      if (!start?.way || !one) return cancel();
      const by = start.way === "down" ? one.clientY - start.y : one.clientX - start.x;
      const quick = Math.abs(by) > 30 && Math.abs(by) / Math.max(1, e.timeStamp - start.at) > 0.5;
      if (start.way === "down" && by > 0 && (by > CLOSE_AT || quick)) {
        from.current = null;
        return onClose();
      }
      const d = by < 0 ? 1 : -1;
      if (start.way === "aside" && has(d) && (Math.abs(by) > TURN_AT || quick)) return turn(d);
      cancel();
    },
    onTouchCancel: cancel,
  };
}
