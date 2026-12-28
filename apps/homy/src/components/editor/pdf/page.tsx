import {
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";
import { type FieldValue, HIGHLIGHT, type Mark, turn } from "./model";
import { FORMS, isCancelled, type PageViewport, type PDFPageProxy } from "./read";
import { BASELINE, LINE } from "./write";

/** The page as it is shown: turned as in its file, and by the member. */
export const viewOf = (proxy: PDFPageProxy, turned: number, scale: number) =>
  proxy.getViewport({ scale, rotation: turn(proxy.rotate, turned) });

/** A page of the PDF, drawn when it comes near the screen, with what is put on it (`children`). */
export function PageCanvas({
  proxy,
  view,
  forms,
  className,
  children,
}: {
  proxy: PDFPageProxy;
  view: PageViewport;
  /** Leave the fields empty: they are over it. */
  forms?: boolean;
  className?: string;
  children?: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => setNear(!!e?.isIntersecting), {
      rootMargin: "800px",
    });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  const { width, height, rotation } = view;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `view` is made again at each render
  useEffect(() => {
    const el = canvas.current;
    if (!near || !el) return;
    // Sharp on dense screens, within what phones can draw.
    const sharp = Math.min(window.devicePixelRatio || 1, Math.sqrt(12_000_000 / (width * height)));
    el.width = Math.round(width * sharp);
    el.height = Math.round(height * sharp);
    const task = proxy.render({
      canvas: el,
      viewport: view,
      transform: sharp === 1 ? undefined : [sharp, 0, 0, sharp, 0, 0],
      annotationMode: forms ? FORMS : undefined,
    });
    task.promise.catch((e) => {
      if (!isCancelled(e)) throw e;
    });
    return () => task.cancel();
  }, [near, proxy, width, height, rotation, forms]);
  return (
    <div
      ref={box}
      className={cn("relative shrink-0 bg-white shadow-md", className)}
      style={{ width, height }}
    >
      <canvas ref={canvas} aria-hidden className="absolute inset-0 size-full" />
      {children}
    </div>
  );
}

/** The lines of a drawing, in its box. */
export function Strokes({
  strokes,
  color,
  line,
  width,
  height,
}: {
  strokes: number[][];
  color: string;
  /** In the unit of `width` and `height`. */
  line: number;
  width: number;
  height: number;
}) {
  return (
    <svg
      aria-hidden
      viewBox={`0 0 ${width} ${height}`}
      className="pointer-events-none absolute inset-0 size-full overflow-visible"
      fill="none"
      stroke={color}
      strokeWidth={line}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {strokes.map((s, i) => {
        const points: string[] = [];
        for (let k = 0; k + 1 < s.length; k += 2)
          points.push(`${(s[k] as number) * width} ${(s[k + 1] as number) * height}`);
        if (points.length === 1) points.push(points[0] as string);
        // biome-ignore lint/suspicious/noArrayIndexKey: strokes never change place
        return <path key={i} d={`M${points.join("L")}`} />;
      })}
    </svg>
  );
}

/** What a mark looks like, in a box of its size at this scale. */
export function MarkLook({ mark, scale }: { mark: Mark; scale: number }) {
  if (mark.kind === "highlight")
    return (
      <span
        className="pointer-events-none absolute inset-0 mix-blend-multiply"
        style={{ background: HIGHLIGHT }}
      />
    );
  if (mark.kind === "drawing") return <Strokes {...mark} />;
  return (
    <svg aria-hidden className="pointer-events-none absolute inset-0 size-full overflow-visible">
      {mark.text.split("\n").map((l, i) => (
        <text
          // biome-ignore lint/suspicious/noArrayIndexKey: lines are their place
          key={i}
          xmlSpace="preserve"
          x={0}
          y={(BASELINE + i * LINE) * mark.size * scale}
          fontSize={mark.size * scale}
          fill={mark.color}
          fontFamily={
            mark.script ? '"Times New Roman", Times, serif' : "Helvetica, Arial, sans-serif"
          }
          fontStyle={mark.script ? "italic" : undefined}
        >
          {l}
        </text>
      ))}
    </svg>
  );
}

/** Where a mark is on the page as it is shown. */
export function placeOf(m: Mark, view: PageViewport) {
  const [left, top] = view.convertToViewportPoint(m.x, m.y) as [number, number];
  return {
    left,
    top,
    width: m.width * view.scale,
    height: m.height * view.scale,
    transformOrigin: "0 0",
    transform: `rotate(${turn(view.rotation, -m.turn)}deg)`,
  };
}

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/**
 * A mark on its page: moved with a finger, the mouse or the arrow keys (Shift: further), resized
 * by its corner or with + and -, removed with Delete.
 */
export function MarkBox({
  mark,
  view,
  label,
  selected,
  onSelect,
  onChange,
  onRemove,
}: {
  mark: Mark;
  view: PageViewport;
  label: string;
  selected: boolean;
  onSelect: () => void;
  /** `key` is the same for the steps of one gesture, which are undone together. */
  onChange: (m: Mark, key: string) => void;
  onRemove: () => void;
}) {
  const { t } = useTranslation();
  const moved = (dx: number, dy: number): Mark => {
    const [left, top] = view.convertToViewportPoint(mark.x, mark.y) as [number, number];
    // Never lost outside of the page.
    const inside = (v: number, max: number) => Math.min(Math.max(v, 0), max - 8);
    const [x, y] = view.convertToPdfPoint(
      inside(left + dx, view.width),
      inside(top + dy, view.height),
    ) as [number, number];
    return { ...mark, x, y };
  };
  const pulled = (dx: number, dy: number): Mark => {
    const a = (-turn(view.rotation, -mark.turn) * Math.PI) / 180;
    const w = (dx * Math.cos(a) - dy * Math.sin(a)) / view.scale;
    const h = (dx * Math.sin(a) + dy * Math.cos(a)) / view.scale;
    if (mark.kind === "highlight")
      return {
        ...mark,
        width: Math.max(6, mark.width + w),
        height: Math.max(6, mark.height + h),
      };
    return scaled(mark, Math.max(1 + w / mark.width, 1 + h / mark.height));
  };
  const drag =
    (change: (dx: number, dy: number) => Mark) => (e: PointerEvent<HTMLButtonElement>) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      onSelect();
      const el = e.currentTarget;
      el.setPointerCapture(e.pointerId);
      const { clientX, clientY } = e;
      const key = `drag-${Date.now()}`;
      const move = (m: globalThis.PointerEvent) =>
        onChange(change(m.clientX - clientX, m.clientY - clientY), key);
      const stop = () => {
        el.removeEventListener("pointermove", move);
        el.removeEventListener("pointerup", stop);
        el.removeEventListener("pointercancel", stop);
      };
      el.addEventListener("pointermove", move);
      el.addEventListener("pointerup", stop);
      el.addEventListener("pointercancel", stop);
    };
  const onKeyDown = (e: KeyboardEvent) => {
    const arrow = ARROWS[e.key];
    const by = (e.shiftKey ? 20 : 2) * view.scale;
    if (arrow) onChange(moved(arrow[0] * by, arrow[1] * by), `keys-${mark.id}`);
    else if (e.key === "+" || e.key === "=") onChange(scaled(mark, 1.1), `keys-${mark.id}`);
    else if (e.key === "-") onChange(scaled(mark, 1 / 1.1), `keys-${mark.id}`);
    else if (e.key === "Delete" || e.key === "Backspace") onRemove();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <div className="absolute" style={placeOf(mark, view)}>
      <MarkLook mark={mark} scale={view.scale} />
      <button
        type="button"
        data-mark={mark.id}
        aria-label={label}
        aria-pressed={selected}
        className={cn(
          // As easy to take as any control, whatever the size of the mark.
          "cursor-grab absolute top-1/2 left-1/2 size-full min-h-11 min-w-11 -translate-1/2 touch-none rounded-sm",
          selected && "ring-2 ring-blue-600",
        )}
        onClick={(e) => {
          e.stopPropagation();
          onSelect();
        }}
        onPointerDown={drag(moved)}
        onKeyDown={onKeyDown}
      />
      {selected && (
        <button
          type="button"
          tabIndex={-1}
          aria-label={t("pdf.resize")}
          className="cursor-grab absolute -right-8 -bottom-8 grid size-11 touch-none place-items-center"
          onClick={(e) => e.stopPropagation()}
          onPointerDown={drag(pulled)}
        >
          <span className="size-4 rounded-full border-2 border-white bg-blue-600 shadow" />
        </button>
      )}
    </div>
  );
}

/** Larger or smaller, in the same place. */
export function scaled(m: Mark, by: number): Mark {
  const k = Math.min(Math.max(by, 8 / Math.max(m.width, m.height)), 900 / Math.max(m.width, 1));
  const size = { width: m.width * k, height: m.height * k };
  return m.kind === "text" ? { ...m, ...size, size: m.size * k } : { ...m, ...size };
}

/** What pdf.js says of a field on a page. */
interface Widget {
  id: string;
  fieldName: string;
  fieldType: "Tx" | "Btn" | "Ch" | "Sig";
  alternativeText?: string;
  rect: [number, number, number, number];
  fieldValue: string | string[] | null;
  readOnly?: boolean;
  hidden?: boolean;
  multiLine?: boolean;
  password?: boolean;
  maxLen?: number;
  checkBox?: boolean;
  radioButton?: boolean;
  exportValue?: string;
  buttonValue?: string;
  options?: { exportValue: string; displayValue: string }[];
}

/** The fields of a form, over the page: the browser's own controls, on the paper's. */
export function Fields({
  proxy,
  view,
  values,
  onChange,
}: {
  proxy: PDFPageProxy;
  view: PageViewport;
  values: Record<string, FieldValue>;
  onChange: (name: string, v: FieldValue) => void;
}) {
  const [widgets, setWidgets] = useState<Widget[]>([]);
  useEffect(() => {
    let live = true;
    proxy.getAnnotations().then((all) => {
      if (live)
        setWidgets(all.filter((a) => a.subtype === "Widget" && !a.hidden && a.fieldType !== "Sig"));
    });
    return () => {
      live = false;
    };
  }, [proxy]);
  return widgets.map((w) => {
    const [a, b] = view.convertToViewportPoint(w.rect[0], w.rect[1]) as [number, number];
    const [c, d] = view.convertToViewportPoint(w.rect[2], w.rect[3]) as [number, number];
    const height = Math.abs(d - b);
    const style = {
      left: Math.min(a, c),
      top: Math.min(b, d),
      width: Math.abs(c - a),
      height,
      fontSize: Math.min(height * 0.7, 12 * view.scale),
    };
    const common = {
      "data-pdf-field": true,
      "aria-label": w.alternativeText || w.fieldName,
      disabled: w.readOnly,
      style,
      className:
        "absolute rounded-xs border-0 bg-blue-500/10 px-0.5 text-neutral-900 hover:bg-blue-500/20 disabled:bg-transparent",
    };
    const v = values[w.fieldName];
    const held = Array.isArray(w.fieldValue) ? (w.fieldValue[0] ?? "") : (w.fieldValue ?? "");
    if (w.checkBox)
      return (
        <input
          key={w.id}
          type="checkbox"
          {...common}
          className={cn(common.className, "accent-blue-700")}
          checked={v === undefined ? held === w.exportValue : v === true}
          onChange={(e) => onChange(w.fieldName, e.target.checked)}
        />
      );
    if (w.radioButton)
      return (
        <input
          key={w.id}
          type="radio"
          {...common}
          aria-label={`${common["aria-label"]}: ${w.buttonValue}`}
          className={cn(common.className, "accent-blue-700")}
          name={w.fieldName}
          checked={(v ?? held) === w.buttonValue}
          onChange={() => onChange(w.fieldName, w.buttonValue ?? "")}
        />
      );
    if (w.fieldType === "Ch") {
      const shown =
        v ?? w.options?.find((o) => o.exportValue === held)?.displayValue ?? String(held);
      return (
        <select
          key={w.id}
          {...common}
          value={String(shown)}
          onChange={(e) => onChange(w.fieldName, e.target.value)}
        >
          <option value="" />
          {w.options?.map((o) => (
            <option key={o.exportValue} value={o.displayValue}>
              {o.displayValue}
            </option>
          ))}
        </select>
      );
    }
    if (w.fieldType !== "Tx") return null;
    const text = {
      ...common,
      value: String(v ?? held),
      maxLength: w.maxLen || undefined,
      onChange: (e: { target: { value: string } }) => onChange(w.fieldName, e.target.value),
    };
    return w.multiLine ? (
      <textarea key={w.id} {...text} className={cn(text.className, "resize-none")} />
    ) : (
      <input key={w.id} type="text" {...text} />
    );
  });
}
