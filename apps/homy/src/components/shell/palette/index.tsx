import {
  type AppId,
  type Found,
  type FoundIn,
  type FoundKind,
  formatDate,
  type Recent,
  rankItems,
  useIsGone,
  usePaletteFavorites,
  usePaletteSearch,
  usePaletteUses,
  useRecents,
  useRemember,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { ArrowLeft, Expand, Search, Sparkles, X } from "lucide-react";
import {
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useApps } from "@/apps";
import { type ItemAction, ItemMenu } from "@/components/item-menu";
import { SpaceMark, useShareAction } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Command,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { Kbd } from "@/components/ui/kbd";
import { MOD, TOUCH } from "@/lib/keys";
import { useAssistant, usePalette } from "@/lib/palette";
import { ShareDialog } from "@/routes/files/share";
import { focusMain } from "../keyboard";
import { useFoundActions, type Windows } from "./actions";
import { type Command as Entry, useCommands } from "./commands";
import { FoundIcon, isRecent, searchPage, targetOf, useDetail, usePlace } from "./found";
import { useQuickAdd } from "./quick-add";

/** How many commands answer what is typed: more than that is a list to read, not a shortcut. */
const MAX_COMMANDS = 8;
const ASK = "ask";

/** ⌘K (Ctrl+K elsewhere), without Shift or Alt. */
function opensPalette(e: globalThis.KeyboardEvent): boolean {
  return e.key.toLowerCase() === "k" && (e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey;
}

/**
 * The command palette: go anywhere, do what the page does, add something, or ask Homy, from any
 * screen and with the keyboard alone.
 */
export function Palette() {
  const { t, i18n } = useTranslation();
  const { open, asking, setOpen } = usePalette();
  // The windows an action opens, which stay once the palette is gone.
  const share = useShareAction();
  const [link, setLink] = useState<{ path: string; name: string } | null>(null);
  // What was picked runs once the palette is gone and focus is back where it was: it may open a
  // window of its own, which must keep the focus it takes.
  const picked = useRef<{ run: () => void; goes?: boolean } | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  // Set while an item's actions are listed: Esc goes back to the results, and only then closes.
  const back = useRef<(() => void) | null>(null);

  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (!opensPalette(e)) return;
      e.preventDefault();
      if (!e.repeat) setOpen(!usePalette.getState().open);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setOpen]);

  return (
    <>
      <Dialog open={open} onOpenChange={(o) => setOpen(o)}>
        <DialogContent
          showCloseButton={false}
          size="xl"
          className="max-sm:top-[max(1rem,env(safe-area-inset-top))] max-sm:bottom-auto sm:top-[18vh] sm:translate-y-0 gap-0 overflow-hidden rounded-xl! p-0"
          onEscapeKeyDown={(e) => {
            if (!back.current) return;
            e.preventDefault();
            back.current();
          }}
          onOpenAutoFocus={() => {
            opener.current = document.activeElement as HTMLElement | null;
          }}
          onCloseAutoFocus={(e) => {
            e.preventDefault();
            const next = picked.current;
            picked.current = null;
            const el = opener.current;
            if (!next?.goes && el?.isConnected && el !== document.body)
              el.focus({ preventScroll: true });
            else focusMain();
            if (next) requestAnimationFrame(next.run);
          }}
        >
          <DialogTitle className="sr-only">{t("palette.title")}</DialogTitle>
          <DialogDescription className="sr-only">{t("palette.hint")}</DialogDescription>
          <Body
            asking={asking}
            back={back}
            windows={{ share, shareLink: setLink }}
            onPick={(next) => {
              picked.current = next;
              setOpen(false);
            }}
          />
        </DialogContent>
      </Dialog>
      {share.dialog}
      <ShareDialog
        item={link}
        onClose={() => setLink(null)}
        date={(iso) => formatDate(iso, i18n.language)}
      />
    </>
  );
}

/** One app, or the commands alone. */
type Scope = FoundIn | "actions";
/** Typed first, these look in one place only. */
const PREFIXES: Record<string, Scope> = { "@": "contacts", "#": "photos", ">": "actions" };

const TYPING_MS = 150;

/** What the palette shows. It lives as long as the palette is open, so each time starts afresh. */
function Body({
  asking,
  back,
  windows,
  onPick,
}: {
  asking: boolean;
  back: RefObject<(() => void) | null>;
  windows: Windows;
  onPick: (next: { run: () => void; goes?: boolean }) => void;
}) {
  const { t } = useTranslation();
  const ask = useAssistant((a) => a.ask);
  const navigate = useNavigate();
  const commands = useCommands();
  const apps = useApps();
  const { uses, used } = usePaletteUses();
  const { remember, forget } = useRemember();
  const isGone = useIsGone();
  const detail = useDetail();
  const place = usePlace();
  const actionsOf = useFoundActions(windows);
  const input = useRef<HTMLInputElement>(null);
  const [scope, setScope] = useState<Scope | null>(null);
  const [query, setQuery] = useState("");
  const q = query.trim();
  const quick = useQuickAdd(scope ? "" : q);
  // The item whose actions are listed instead of the results, which come back as they were.
  const [acting, setActing] = useState<{ row: Row; actions: ItemAction[] } | null>(null);
  // The apps are asked once typing pauses.
  const [words, setWords] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setWords(q), q ? TYPING_MS : 0);
    return () => clearTimeout(timer);
  }, [q]);
  const looked = usePaletteSearch(
    scope === "actions" || !q ? "" : words,
    scope === "actions" ? null : scope,
    t("shopping.defaultList"),
  );
  const recents = useRecents();
  const favorites = usePaletteFavorites(!q && !scope);

  const open = (kind: FoundKind, id: string, title: string, spaceId?: string, f?: Found) => {
    const { to, search } = targetOf(kind, id, f);
    const run = () => void navigate({ to, search: (search ?? {}) as never });
    if (f) {
      if (isRecent(kind)) remember({ kind, id, title, spaceId });
      return onPick({ run });
    }
    // Opened from memory: it may have been deleted since.
    onPick({
      run: () =>
        void isGone(kind, id).then((gone) => {
          if (!gone) return run();
          forget({ kind, id });
          toast.error(t("palette.gone", { name: title }));
        }),
    });
  };

  const commandRow = (c: Entry): Row => ({
    id: c.id,
    icon: <c.icon />,
    label: c.label,
    hint: c.hint,
    checked: c.checked,
    opens: c.opens,
    run: () => {
      used(c.id);
      onPick(c);
    },
  });
  const memoryRow = (from: string) => (r: Recent) => ({
    id: `${from}:${r.kind}:${r.id}`,
    icon: <FoundIcon kind={r.kind} id={r.id} />,
    label: r.title,
    hint: place(r),
    spaceId: r.spaceId,
    run: () => open(r.kind, r.id, r.title, r.spaceId),
  });
  const mine = commands.filter((c) => !scope || scope === "actions" || c.app === scope);
  const of = (start: Entry["start"]) => mine.filter((c) => c.start === start).map(commandRow);

  const act = (a: ItemAction) => onPick({ run: () => a.onSelect?.() });
  const matching = q ? rankItems(mine, q, uses) : [];
  const quickGroup: Group = {
    id: "quick",
    heading: t("palette.new"),
    rows: quick
      ? [
          {
            id: "quick",
            icon: quick.icon,
            label: quick.label,
            hint: quick.hint,
            run: () => onPick(quick),
          },
        ]
      : [],
  };
  // "add milk" is hardly a search; "3 May" or "new event tomorrow" may be one, or a command.
  const quickFirst = !!quick?.sure && matching.length === 0;

  const groups: Group[] = q
    ? [
        ...(quickFirst ? [quickGroup] : []),
        {
          id: "commands",
          heading: t("palette.commands"),
          rows: matching
            .slice(0, scope === "actions" ? MAX_COMMANDS * 2 : MAX_COMMANDS)
            .map(commandRow),
        },
        ...(quickFirst ? [] : [quickGroup]),
        ...looked.map((g): Group => {
          const name = t(`nav.${g.in}`);
          const page = searchPage(g.in, q);
          const more: Row = {
            id: `more:${g.in}`,
            icon: <Search />,
            label: t("palette.seeAll", { app: name }),
            run: () =>
              page
                ? onPick({
                    goes: true,
                    run: () => void navigate({ to: page.to, search: page.search as never }),
                  })
                : setScope(g.in),
          };
          return {
            id: g.in,
            heading: name,
            note: g.failed ? t("palette.failed", { app: name }) : undefined,
            rows: [
              ...g.items.map((f) => ({
                id: `${f.kind}:${f.id}`,
                icon: <FoundIcon kind={f.kind} id={f.id} found={f} />,
                label: f.title,
                loose: f.loose,
                hint: detail(f),
                spaceId: f.spaceId,
                actions: actionsOf(f),
                run: () => open(f.kind, f.id, f.title, f.spaceId, f),
              })),
              ...(g.more && (page || !scope) ? [more] : []),
            ],
          };
        }),
      ]
    : [
        {
          id: "page",
          heading: t("palette.onThisPage"),
          // The heading says where they are.
          rows: of("page").map((r) => ({ ...r, hint: undefined })),
        },
        ...(scope
          ? []
          : [
              {
                id: "recent",
                heading: t("palette.recent"),
                rows: recents.slice(0, 5).map(memoryRow("recent")),
              },
              {
                id: "favorite",
                heading: t("palette.favorites"),
                rows: favorites.slice(0, 5).map(memoryRow("favorite")),
              },
            ]),
        { id: "place", heading: t("keyboard.goTo"), rows: of("place") },
        { id: "create", heading: t("palette.new"), rows: of("create") },
      ];
  const pending = !!q && scope !== "actions" && (words !== q || looked.some((g) => g.pending));
  const rows = groups.flatMap((g) => g.rows);

  // Asking comes first when it is what the member came for.
  const askFirst = !scope && (asking || q.endsWith("?"));
  const [current, setCurrent] = useState("");
  // Until the member picks a row, the first that holds the words is: found late, it takes the place
  // of "Ask Homy" or of a loose match, but never of another row.
  const chosen = useRef(false);
  const sure = rows.find((r) => !r.loose);
  const best = sure ?? rows[0];
  const currentRow = rows.find((r) => r.id === current);
  const giveWay =
    !!q && !askFirst && !!best && best.id !== current && (!currentRow || !!currentRow.loose);
  useEffect(() => {
    if (!chosen.current && giveWay && best) setCurrent(best.id);
  }, [giveWay, best]);
  // Enter pressed before the apps answered: it opens the first thing found, and asks Homy only when
  // there is nothing.
  const [hurried, setHurried] = useState(false);
  useEffect(() => {
    if (!hurried || (pending && !sure)) return;
    setHurried(false);
    if (best) best.run();
    else if (!scope) onPick({ run: () => ask(q) });
  });

  /** The same actions by right click or a long press. */
  const menuOf = (r: Row) =>
    r.actions?.length
      ? [
          { label: t("itemMenu.open"), icon: Expand, onSelect: r.run },
          ...r.actions.map((a) => ({ ...a, onSelect: () => act(a) })),
        ]
      : [];
  const showActions = (row: Row) => {
    if (!row.actions?.length) return;
    chosen.current = true;
    setActing({ row, actions: row.actions });
    setCurrent("act:0");
  };
  /** Back to the results, on the same item. */
  const leaveActions = () => {
    if (acting) setCurrent(acting.row.id);
    setActing(null);
  };

  useEffect(() => {
    back.current = acting ? leaveActions : null;
    return () => {
      back.current = null;
    };
  });

  const type = (text: string) => {
    chosen.current = false;
    setHurried(false);
    setActing(null);
    const asked = scope || query ? undefined : PREFIXES[text[0] ?? ""];
    if (asked && (asked === "actions" || apps.some((a) => a.id === asked))) {
      setScope(asked);
      setQuery(text.slice(1));
    } else setQuery(text);
  };
  const lookIn = (next: Scope | null) => {
    chosen.current = false;
    setScope(next);
    setQuery("");
    setCurrent("");
    input.current?.focus();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) chosen.current = true;
    if (e.target !== input.current) return;
    const row = rows.find((r) => r.id === current);
    if (acting) {
      if (e.key === "Backspace" || e.key === "ArrowLeft") {
        e.preventDefault();
        leaveActions();
      }
      return;
    }
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      if (row) showActions(row);
      return;
    }
    if (e.key === "Backspace" && scope && !query) {
      e.preventDefault();
      lookIn(null);
    }
    if (e.key === "Enter" && pending && !sure && !askFirst && !chosen.current) {
      e.preventDefault();
      setHurried(true);
      return;
    }
    const app = row?.opens;
    if (e.key === "Tab" && !e.shiftKey && app && app !== scope) {
      e.preventDefault();
      lookIn(app);
    }
  };

  const placeholder = t(
    scope ? "palette.lookIn" : asking ? "ask.placeholder" : "palette.placeholder",
  );
  const scopeName = scope && t(scope === "actions" ? "palette.commands" : `nav.${scope}`);
  const askRow = !scope && (
    <CommandGroup key={ASK}>
      <CommandItem value={ASK} onSelect={() => onPick({ run: () => ask(q) })}>
        <Sparkles className="text-brand" />
        <span className="truncate">{q ? t("assistant.askThis", { q }) : t("assistant.title")}</span>
      </CommandItem>
    </CommandGroup>
  );
  const picked = rows.find((r) => r.id === current);
  const opens = picked?.opens;

  return (
    <Command
      shouldFilter={false}
      loop
      value={current}
      onValueChange={setCurrent}
      onKeyDown={onKeyDown}
      onPointerMove={() => {
        chosen.current = true;
      }}
    >
      <CommandInput
        ref={input}
        placeholder={placeholder}
        aria-label={scopeName ? `${placeholder}: ${scopeName}` : placeholder}
        value={query}
        onValueChange={type}
      />
      {scopeName && (
        <div className="px-2 pb-1">
          <Button
            variant="secondary"
            size="sm"
            className="rounded-full"
            onClick={() => lookIn(null)}
            aria-label={t("palette.leave", { app: scopeName })}
          >
            {scopeName}
            <X />
          </Button>
        </div>
      )}
      <CommandList className="max-h-[min(26rem,55dvh)]">
        {acting ? (
          <CommandGroup heading={t("palette.actionsFor", { name: acting.row.label })}>
            {acting.actions.map((a, i) => (
              <CommandItem key={a.label} value={`act:${i}`} onSelect={() => act(a)}>
                {a.icon && <a.icon />}
                <span className="truncate">{a.label}</span>
              </CommandItem>
            ))}
            <CommandItem value="act:back" onSelect={leaveActions}>
              <ArrowLeft />
              {t("palette.back")}
            </CommandItem>
          </CommandGroup>
        ) : (
          <>
            {askFirst && askRow}
            {groups.map(
              (g) =>
                (g.rows.length > 0 || g.note) && (
                  <CommandGroup key={g.id} heading={g.heading}>
                    {g.rows.map((r) => (
                      <ItemMenu key={r.id} actions={menuOf(r)}>
                        <CommandItem
                          value={r.id}
                          data-checked={r.checked || undefined}
                          onSelect={r.run}
                        >
                          {r.icon}
                          <span className="truncate">{r.label}</span>
                          {r.hint && (
                            <span className="min-w-0 flex-1 truncate text-xs text-muted-foreground">
                              {r.hint}
                            </span>
                          )}
                          {r.spaceId && <SpaceMark spaceId={r.spaceId} still />}
                        </CommandItem>
                      </ItemMenu>
                    ))}
                    {g.note && <p className="px-3 py-2 text-xs text-muted-foreground">{g.note}</p>}
                  </CommandGroup>
                ),
            )}
            {!askFirst && askRow}
            {scope && q && !pending && rows.length === 0 && (
              <p className="px-3 py-8 text-center text-sm text-muted-foreground">
                {t("palette.nothing")}
              </p>
            )}
          </>
        )}
      </CommandList>
      <p role="status" className="sr-only">
        {q && !pending ? t("palette.count", { count: rows.length }) : ""}
      </p>
      {!TOUCH && (
        <div
          aria-hidden
          className="flex min-h-10 items-center gap-4 border-t border-border/60 px-4 text-xs text-muted-foreground"
        >
          {acting ? (
            <Hint keys="Esc">{t("palette.back")}</Hint>
          ) : opens && opens !== scope ? (
            <Hint keys="Tab">{t("palette.tab", { app: t(`nav.${opens}`) })}</Hint>
          ) : picked?.actions?.length ? (
            <Hint keys={`${MOD} ↵`}>{t("palette.actions")}</Hint>
          ) : q || scope ? (
            <Hint keys="↵">{t("palette.choose")}</Hint>
          ) : (
            <>
              {apps.some((a) => a.id === "contacts") && <Hint keys="@">{t("nav.contacts")}</Hint>}
              {apps.some((a) => a.id === "photos") && <Hint keys="#">{t("nav.photos")}</Hint>}
              <Hint keys=">">{t("palette.commands")}</Hint>
            </>
          )}
          {pending && <span className="ml-auto">{t("palette.looking")}</span>}
        </div>
      )}
    </Command>
  );
}

/** A line of the palette. */
interface Row {
  id: string;
  icon: ReactNode;
  label: string;
  hint?: string;
  checked?: boolean;
  spaceId?: string;
  /** Found by a likeness or its content: highlighted only when nothing holds the words. */
  loose?: boolean;
  /** What else can be done to it: ⌘Enter, right click or a long press. */
  actions?: ItemAction[];
  /** The app it opens: Tab looks in it only. */
  opens?: AppId;
  run: () => void;
}

interface Group {
  id: string;
  heading: string;
  rows: Row[];
  /** Something to say under the rows. */
  note?: string;
}

function Hint({ keys, children }: { keys: string; children: ReactNode }) {
  return (
    <span className="flex items-center gap-1.5">
      <Kbd>{keys}</Kbd>
      {children}
    </span>
  );
}
