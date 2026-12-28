import { type Corner, type Crop, moveCrop, pullCorner } from "@homy/core";
import type { KeyboardEvent, PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";

const CORNERS: [Corner, string, string][] = [
  ["top-left", "-top-5 -left-5 cursor-nwse-resize", "top-4 left-4 border-t-4 border-l-4"],
  ["top-right", "-top-5 -right-5 cursor-nesw-resize", "top-4 right-4 border-t-4 border-r-4"],
  ["bottom-left", "-bottom-5 -left-5 cursor-nesw-resize", "bottom-4 left-4 border-b-4 border-l-4"],
  [
    "bottom-right",
    "-right-5 -bottom-5 cursor-nwse-resize",
    "right-4 bottom-4 border-r-4 border-b-4",
  ],
];
const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/**
 * What is kept of a picture: a frame to move and to pull by its corners, with a finger, a mouse or
 * the arrow keys (Shift: further). It fills the box of the picture, its parent.
 */
export function CropFrame({
  crop,
  shape,
  onChange,
}: {
  crop: Crop;
  /** Its width over its height (as parts of the picture) when it is fixed. */
  shape: number | null;
  onChange: (c: Crop) => void;
}) {
  const { t } = useTranslation();
  const change = (corner: Corner | null, from: Crop, dx: number, dy: number) =>
    onChange(corner ? pullCorner(from, corner, dx, dy, shape) : moveCrop(from, dx, dy));

  const handlers = (corner: Corner | null) => ({
    onPointerDown: (e: PointerEvent<HTMLElement>) => {
      if (e.button !== 0) return;
      const el = e.currentTarget;
      const box = el.closest("[data-crop-box]")?.getBoundingClientRect();
      if (!box) return;
      e.stopPropagation();
      el.setPointerCapture(e.pointerId);
      const { clientX, clientY } = e;
      const move = (m: globalThis.PointerEvent) =>
        change(corner, crop, (m.clientX - clientX) / box.width, (m.clientY - clientY) / box.height);
      const stop = () => {
        el.removeEventListener("pointermove", move);
        el.removeEventListener("pointerup", stop);
        el.removeEventListener("pointercancel", stop);
      };
      el.addEventListener("pointermove", move);
      el.addEventListener("pointerup", stop);
      el.addEventListener("pointercancel", stop);
    },
    onKeyDown: (e: KeyboardEvent) => {
      const arrow = ARROWS[e.key];
      if (!arrow) return;
      e.preventDefault();
      e.stopPropagation();
      const by = e.shiftKey ? 0.1 : 0.01;
      change(corner, crop, arrow[0] * by, arrow[1] * by);
    },
  });

  return (
    <div className="absolute inset-0 overflow-visible">
      <div
        className="absolute"
        style={{
          left: `${crop.x * 100}%`,
          top: `${crop.y * 100}%`,
          width: `${crop.width * 100}%`,
          height: `${crop.height * 100}%`,
        }}
      >
        <button
          type="button"
          aria-label={t("editor.frame")}
          data-testid="crop-frame"
          className="cursor-grab absolute inset-0 touch-none rounded-none border border-white/80"
          {...handlers(null)}
        >
          {/* Thirds, to place what matters. */}
          <span className="pointer-events-none absolute inset-y-0 left-1/3 w-1/3 border-x border-white/30" />
          <span className="pointer-events-none absolute inset-x-0 top-1/3 h-1/3 border-y border-white/30" />
        </button>
        {CORNERS.map(([corner, place, mark]) => (
          <button
            key={corner}
            type="button"
            aria-label={t(`editor.corner_${corner.replace("-", "_") as "top_left"}`)}
            className={cn("cursor-grab absolute size-11 touch-none", place)}
            {...handlers(corner)}
          >
            <span className={cn("pointer-events-none absolute size-5 border-white", mark)} />
          </button>
        ))}
      </div>
    </div>
  );
}
