import { NOTHING_PICKED, selectItems } from "@homy/core";
import { ArrowLeft, ArrowRight, FileOutput, RotateCwSquare, Trash2 } from "lucide-react";
import { type KeyboardEvent, type MouseEvent, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { pickKeys, pickMode } from "@/lib/selecting";
import { cn } from "@/lib/utils";
import { type EditPage, movePage } from "./model";
import { MarkLook, PageCanvas, placeOf, viewOf } from "./page";
import type { PDFPageProxy } from "./read";

const SIZE = 150;

/** The pages side by side: put them in order, pick some, turn, take out or remove them. */
export function PagesGrid({
  pages,
  pageOf,
  picked,
  onPick,
  onMove,
  onTurn,
  onDelete,
  onExtract,
}: {
  pages: EditPage[];
  pageOf: (p: EditPage) => PDFPageProxy | undefined;
  picked: Set<string>;
  onPick: (ids: Set<string>) => void;
  onMove: (pages: EditPage[]) => void;
  onTurn: (ids: Set<string>) => void;
  onDelete: (ids: Set<string>) => void;
  /** Unset: no new file can be made. */
  onExtract?: (ids: Set<string>) => void;
}) {
  const { t } = useTranslation();
  const [dragged, setDragged] = useState<number | null>(null);
  /** The page would go before this one. */
  const [over, setOver] = useState<number | null>(null);
  /** Where the last range starts, and what it brought. */
  const range = useRef(NOTHING_PICKED);
  /** What this list picked last: anything else (all, none) was picked outside, and ends the range. */
  const mine = useRef(picked);
  const pick = (e: MouseEvent | KeyboardEvent, id: string) => {
    const next = selectItems(
      pages.map((p) => p.id),
      {
        selected: [...picked],
        anchor: range.current.anchor,
        ranged: picked === mine.current ? range.current.ranged : [],
      },
      id,
      pickMode(e, true) ?? "toggle",
    );
    range.current = next;
    mine.current = new Set(next.selected);
    onPick(mine.current);
  };
  const move = (from: number, to: number) => {
    const id = pages[from]?.id;
    onMove(movePage(pages, from, to));
    // It keeps the focus where it now is.
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>(`[data-pdf-page="${id}"]`)?.focus(),
    );
  };
  return (
    <ul
      className="mx-auto flex max-w-5xl flex-wrap justify-center gap-4 p-4 max-sm:gap-x-3"
      onDragOver={(e) => dragged !== null && e.preventDefault()}
    >
      {pages.map((p, i) => {
        const proxy = pageOf(p);
        if (!proxy) return null;
        const one = viewOf(proxy, p.turned, 1);
        const view = viewOf(proxy, p.turned, SIZE / Math.max(one.width, one.height));
        const alone = new Set([p.id]);
        const actions = [
          i > 0 && {
            label: t("pdf.moveBefore"),
            icon: ArrowLeft,
            onSelect: () => move(i, i - 1),
          },
          i < pages.length - 1 && {
            label: t("pdf.moveAfter"),
            icon: ArrowRight,
            onSelect: () => move(i, i + 2),
          },
          { label: t("pdf.turn"), icon: RotateCwSquare, onSelect: () => onTurn(alone) },
          !!onExtract &&
            pages.length > 1 && {
              label: t("pdf.extract", { count: 1 }),
              icon: FileOutput,
              onSelect: () => onExtract(alone),
            },
          pages.length > 1 && {
            label: t("pdf.deletePage", { count: 1 }),
            icon: Trash2,
            destructive: true,
            separated: true,
            onSelect: () => onDelete(alone),
          },
        ];
        const keys = pickKeys((e) => pick(e, p.id));
        const name = t("pdf.page", { n: i + 1 });
        const before = over === i && dragged !== null && dragged !== i && dragged !== i - 1;
        return (
          <li
            key={p.id}
            className="relative flex w-44 flex-col max-sm:w-[calc(50%-0.5rem)] items-center gap-1"
          >
            {before && (
              <span className="absolute inset-y-2 -left-2.5 w-1 rounded-full bg-primary" />
            )}
            <ItemMenu actions={actions}>
              <button
                type="button"
                draggable
                data-pdf-page={p.id}
                aria-label={name}
                aria-pressed={picked.has(p.id)}
                className={cn(
                  "grid h-44 w-full cursor-pointer place-items-center rounded-2xl transition-colors hover:bg-secondary/60 motion-reduce:transition-none",
                  picked.has(p.id) && "bg-secondary ring-2 ring-primary",
                  dragged === i && "opacity-40",
                )}
                onClick={(e) => pick(e, p.id)}
                onKeyUp={keys.onKeyUp}
                onKeyDown={(e) => {
                  keys.onKeyDown(e);
                  if (!e.altKey) return;
                  if (e.key === "ArrowLeft" && i > 0) move(i, i - 1);
                  else if (e.key === "ArrowRight" && i < pages.length - 1) move(i, i + 2);
                  else return;
                  e.preventDefault();
                }}
                onDragStart={(e) => {
                  e.dataTransfer.effectAllowed = "move";
                  setDragged(i);
                }}
                onDragEnd={() => {
                  setDragged(null);
                  setOver(null);
                }}
                onDragOver={(e) => {
                  if (dragged === null) return;
                  e.preventDefault();
                  const r = e.currentTarget.getBoundingClientRect();
                  setOver(e.clientX < r.left + r.width / 2 ? i : i + 1);
                }}
                onDrop={(e) => {
                  e.preventDefault();
                  if (dragged !== null && over !== null) onMove(movePage(pages, dragged, over));
                  setDragged(null);
                  setOver(null);
                }}
              >
                <PageCanvas proxy={proxy} view={view} className="pointer-events-none">
                  {p.marks.map((m) => (
                    <span key={m.id} className="absolute" style={placeOf(m, view)}>
                      <MarkLook mark={m} scale={view.scale} />
                    </span>
                  ))}
                </PageCanvas>
              </button>
            </ItemMenu>
            <span className="flex items-center gap-1 text-sm text-muted-foreground tabular-nums">
              {i + 1}
              <ItemMenuButton label={t("itemMenu.actions", { name })} actions={actions} />
            </span>
          </li>
        );
      })}
    </ul>
  );
}
