import { type CsvTable, columnName, csvSeparator, readCsv, writeCsv } from "@homy/core";
import {
  ArrowDownToLine,
  ArrowLeftToLine,
  ArrowRightToLine,
  ArrowUpToLine,
  Plus,
  Redo2,
  Trash2,
  Undo2,
} from "lucide-react";
import { memo, type ReactElement, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { DropdownItems, type ItemActions, ItemMenu, shownActions } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useMedia } from "@/lib/media";
import { cn } from "@/lib/utils";

type Rows = string[][];

/** Rows drawn above and below the ones on screen. */
const AHEAD = 10;
const MIN_CH = 8;
const MAX_CH = 32;

const pad = (row: string[], width: number) =>
  row.length < width ? [...row, ...Array<string>(width - row.length).fill("")] : row;

/** A CSV file as a table: cells to type in, rows and columns to add and remove. */
export function CsvEditor({
  name,
  value,
  onChange,
  readOnly,
}: {
  name: string;
  value: string;
  onChange: (text: string) => void;
  readOnly?: boolean;
}) {
  const { t } = useTranslation();
  const [made] = useState<CsvTable>(() => readCsv(value, csvSeparator(value, name)));
  const [rows, setRows] = useState<Rows>(made.rows.length ? made.rows : [[""]]);
  // What Undo goes back to. Typing in one cell is one step.
  const past = useRef<Rows[]>([]);
  const next = useRef<Rows[]>([]);
  const step = useRef<string | null>(null);
  const latest = useRef(rows);

  const show = (r: Rows) => {
    latest.current = r;
    setRows(r);
    onChange(writeCsv({ ...made, rows: r }));
  };
  const change = (r: Rows, what: string | null = null) => {
    if (what === null || step.current !== what) past.current.push(latest.current);
    step.current = what;
    next.current = [];
    show(r);
  };
  const travel = (from: Rows[], to: Rows[]) => {
    const r = from.pop();
    if (!r) return;
    to.push(latest.current);
    step.current = null;
    show(r);
  };
  const undo = () => travel(past.current, next.current);
  const redo = () => travel(next.current, past.current);

  const width = useMemo(() => rows.reduce((w, r) => Math.max(w, r.length), 1), [rows]);
  // Columns keep the width they opened with while someone types.
  const [first] = useState(rows);
  const widths = useMemo(
    () =>
      Array.from({ length: width }, (_, c) => {
        let ch = MIN_CH;
        for (const r of first.slice(0, 100)) ch = Math.max(ch, r[c]?.length ?? 0);
        return `calc(${Math.min(ch, MAX_CH)}ch + 1.75rem)`;
      }),
    [first, width],
  );

  // Only the rows on screen are drawn: a bank's export has thousands.
  const rowHeight = useMedia("(any-pointer: coarse)") ? 45 : 41; // with the line under it
  const box = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, height: 800 });
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const read = () => setView({ top: el.scrollTop, height: el.clientHeight });
    read();
    const size = new ResizeObserver(read);
    size.observe(el);
    el.addEventListener("scroll", read, { passive: true });
    return () => {
      size.disconnect();
      el.removeEventListener("scroll", read);
    };
  }, []);
  const from = Math.max(0, Math.floor(view.top / rowHeight) - AHEAD);
  const to = Math.min(rows.length, Math.ceil((view.top + view.height) / rowHeight) + AHEAD);

  // The cell to go to once it is drawn.
  const target = useRef<[number, number] | null>(null);
  const reach = () => {
    const at = target.current;
    const cell = at && box.current?.querySelector<HTMLElement>(`[data-cell="${at[0]}:${at[1]}"]`);
    if (!cell) return;
    target.current = null;
    cell.focus();
    if (cell instanceof HTMLInputElement) cell.select();
  };
  useEffect(reach);
  const goTo = (r: number, c: number) => {
    if (r < 0 || r >= latest.current.length) return;
    target.current = [r, c];
    const el = box.current;
    if (el) {
      // Clear of the column names at the top.
      const top = r * rowHeight;
      if (top < el.scrollTop) el.scrollTop = top;
      else if (top + 2 * rowHeight > el.scrollTop + el.clientHeight)
        el.scrollTop = top + 2 * rowHeight - el.clientHeight;
    }
    reach();
  };

  const type = (r: number, c: number, text: string) =>
    change(
      latest.current.map((row, i) => {
        if (i !== r) return row;
        const cells = [...pad(row, c + 1)];
        cells[c] = text;
        return cells;
      }),
      `${r}:${c}`,
    );
  const typed = useRef(type);
  typed.current = type;
  const went = useRef(goTo);
  went.current = goTo;

  const addRow = (at: number) => {
    change([
      ...latest.current.slice(0, at),
      Array<string>(width).fill(""),
      ...latest.current.slice(at),
    ]);
    goTo(at, 0);
  };
  const addColumn = (at: number) =>
    change(
      latest.current.map((row) => {
        const cells = pad(row, at);
        return [...cells.slice(0, at), "", ...cells.slice(at)];
      }),
    );
  const rowActions = (r: number): ItemActions => [
    { label: t("editor.rowAbove"), icon: ArrowUpToLine, onSelect: () => addRow(r) },
    { label: t("editor.rowBelow"), icon: ArrowDownToLine, onSelect: () => addRow(r + 1) },
    {
      label: t("editor.deleteRow"),
      icon: Trash2,
      destructive: true,
      separated: true,
      disabled: rows.length < 2,
      onSelect: () => change(latest.current.filter((_, i) => i !== r)),
    },
  ];
  const columnActions = (c: number): ItemActions => [
    { label: t("editor.columnBefore"), icon: ArrowLeftToLine, onSelect: () => addColumn(c) },
    { label: t("editor.columnAfter"), icon: ArrowRightToLine, onSelect: () => addColumn(c + 1) },
    {
      label: t("editor.deleteColumn"),
      icon: Trash2,
      destructive: true,
      separated: true,
      disabled: width < 2,
      onSelect: () => change(latest.current.map((row) => row.filter((_, i) => i !== c))),
    },
  ];
  const rowMenu = useRef(rowActions);
  rowMenu.current = rowActions;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {!readOnly && (
        <div className="flex items-center gap-1 overflow-x-auto border-b border-border px-3 py-1.5">
          <Button variant="ghost" onClick={() => addRow(rows.length)}>
            <Plus />
            {t("editor.addRow")}
          </Button>
          <Button variant="ghost" onClick={() => addColumn(width)}>
            <Plus />
            {t("editor.addColumn")}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            className="ml-auto shrink-0"
            aria-label={t("editor.undo")}
            title={t("editor.undo")}
            disabled={past.current.length === 0}
            onClick={undo}
          >
            <Undo2 />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            className="shrink-0"
            aria-label={t("editor.redo")}
            title={t("editor.redo")}
            disabled={next.current.length === 0}
            onClick={redo}
          >
            <Redo2 />
          </Button>
        </div>
      )}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: Undo and Redo of the cells inside */}
      <div
        ref={box}
        className="focus-inset min-h-0 flex-1 overflow-auto"
        onKeyDown={(e) => {
          if (!(e.metaKey || e.ctrlKey) || e.altKey || readOnly) return;
          const key = e.key.toLowerCase();
          if (key !== "z" && key !== "y") return;
          e.preventDefault();
          if (key === "y" || e.shiftKey) redo();
          else undo();
        }}
      >
        <table
          aria-label={t("editor.content", { name })}
          aria-rowcount={rows.length + 1}
          className="table-fixed border-separate border-spacing-0 text-sm"
          style={{ width: "max-content" }}
        >
          <colgroup>
            <col style={{ width: "4rem" }} />
            {widths.map((w, c) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a column is its place
              <col key={c} style={{ width: w }} />
            ))}
          </colgroup>
          <thead>
            <tr aria-rowindex={1} style={{ height: rowHeight }}>
              <td className="sticky top-0 left-0 z-20 border-r border-b border-border bg-muted" />
              {widths.map((_, c) => (
                <th
                  // biome-ignore lint/suspicious/noArrayIndexKey: a column is its place
                  key={c}
                  scope="col"
                  style={{ height: rowHeight }}
                  className="sticky top-0 z-10 border-r border-b border-border bg-muted p-0 font-medium text-muted-foreground"
                >
                  <Handle
                    label={t("editor.column", { name: columnName(c) })}
                    actions={readOnly ? [] : columnActions(c)}
                  >
                    {columnName(c)}
                  </Handle>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {from > 0 && <tr aria-hidden style={{ height: from * rowHeight }} />}
            {rows.slice(from, to).map((row, i) => (
              <Row
                // biome-ignore lint/suspicious/noArrayIndexKey: a row is its place
                key={from + i}
                row={row}
                index={from + i}
                width={width}
                height={rowHeight}
                readOnly={!!readOnly}
                typed={typed}
                went={went}
                menu={rowMenu}
              />
            ))}
            {to < rows.length && (
              <tr aria-hidden style={{ height: (rows.length - to) * rowHeight }} />
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}

/** The name of a row or a column, with its actions on a click, a right click or a long press. */
function Handle({
  label,
  actions,
  children,
}: {
  label: string;
  actions: ItemActions;
  children: string;
}) {
  const list = shownActions(actions);
  if (!list.length) return <span className="grid h-full place-items-center">{children}</span>;
  const button: ReactElement = (
    <button
      type="button"
      aria-label={label}
      className="focus-inset grid size-full place-items-center hover:bg-accent"
    >
      {children}
    </button>
  );
  return (
    <DropdownMenu>
      <ItemMenu actions={actions}>
        <div className="h-full">
          <DropdownMenuTrigger asChild>{button}</DropdownMenuTrigger>
        </div>
      </ItemMenu>
      <DropdownMenuContent align="start">
        <DropdownItems actions={list} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

const Row = memo(function Row({
  row,
  index,
  width,
  height,
  readOnly,
  typed,
  went,
  menu,
}: {
  row: string[];
  index: number;
  width: number;
  height: number;
  readOnly: boolean;
  typed: React.RefObject<(r: number, c: number, text: string) => void>;
  went: React.RefObject<(r: number, c: number) => void>;
  menu: React.RefObject<(r: number) => ItemActions>;
}) {
  const { t } = useTranslation();
  return (
    <tr aria-rowindex={index + 2} style={{ height }}>
      <th
        scope="row"
        style={{ height }}
        className="sticky left-0 z-10 border-r border-b border-border bg-muted p-0 font-normal text-muted-foreground tabular-nums"
      >
        <Handle
          label={t("editor.row", { n: index + 1 })}
          actions={readOnly ? [] : menu.current(index)}
        >
          {String(index + 1)}
        </Handle>
      </th>
      {Array.from({ length: width }, (_, c) => {
        const value = row[c] ?? "";
        const props = {
          value,
          readOnly,
          "data-cell": `${index}:${c}`,
          "aria-label": t("editor.cell", { column: columnName(c), row: index + 1 }),
          onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
            typed.current(index, c, e.target.value),
          onKeyDown: (e: React.KeyboardEvent) => {
            if (e.nativeEvent.isComposing) return;
            const d =
              e.key === "ArrowDown" || (e.key === "Enter" && !e.shiftKey)
                ? 1
                : e.key === "ArrowUp" || e.key === "Enter"
                  ? -1
                  : 0;
            if (!d) return;
            e.preventDefault();
            went.current(index + d, c);
          },
          className: cn(
            "focus-inset block size-full resize-none overflow-hidden bg-transparent px-3 outline-none",
            index === 0 && "font-medium",
          ),
        };
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: a cell is its place
          <td key={c} className="border-r border-b border-border p-0" style={{ height }}>
            {value.includes("\n") ? (
              // An input would drop the line breaks of the cell.
              <textarea rows={1} {...props} />
            ) : (
              <input type="text" {...props} />
            )}
          </td>
        );
      })}
    </tr>
  );
});
