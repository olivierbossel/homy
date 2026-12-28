import {
  iconOf,
  leastUsedIcon,
  type Space,
  type SpaceIconName,
  type SpaceInfo,
  useCreateSpace,
  useIsMarked,
  useMe,
  useMembers,
  useShareItem,
  useSpaceByWord,
  useSpaceFor,
  useSpaceOf,
  useSpaceSelection,
  useSpaces,
  useSpaceWord,
} from "@homy/core";
import { cn } from "cn";
import {
  ChevronsUpDown,
  Clock,
  Filter,
  Layers,
  Plus,
  Share2,
  UserRound,
  UsersRound,
} from "lucide-react";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import type { ItemAction } from "@/components/item-menu";
import { navRow } from "@/components/shell/nav-row";
import { IconPicker, SPACE_GLYPHS, SpaceBadge, SpaceIcon } from "@/components/space-look";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverTitle,
  PopoverTrigger,
} from "@/components/ui/popover";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { errorMessage } from "@/lib/errors";
import { MOD, TOUCH } from "@/lib/keys";

/** The shared spaces the member is in. */
function useSharedSpaces(): SpaceInfo[] {
  return (useSpaces().data ?? []).filter((s) => s.kind === "shared");
}

/** A shared space's name, or its members' first names. */
export function spaceLabel(s: SpaceInfo): string {
  return s.name || s.members.map((m) => m.name.split(" ")[0]).join(", ");
}

/** A space's name as the member reads it: Family, Mine, a child's space, or a shared space. */
export function useSpaceName(): (s: SpaceInfo) => string {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = useMembers().data;
  return (s) => {
    if (s.kind === "family") return t("spaces.family");
    if (s.kind === "shared") return spaceLabel(s);
    if (s.owner_user_id === me) return t("spaces.mine");
    const name = members?.find((m) => m.user_id === s.owner_user_id)?.name ?? "";
    return t("spaces.spaceOf", { name: name.split(" ")[0] });
  };
}

/** A space as forms name it (`mine`, `family` or an id), as the member reads it. */
export function useSpaceLabel(): (space: Space) => string {
  const { t } = useTranslation();
  const spaces = useSpaces().data ?? [];
  const of = useSpaceOf();
  const name = useSpaceName();
  return (space) => {
    if (space === "family" || space === "mine") return t(`spaces.${space}`);
    const found = spaces.find((s) => s.id === space && of(s.id).ownership !== "family");
    return found ? name(found) : t("spaces.family");
  };
}

/** Who sees what is in a space, in a few words. */
export function useAudience(): (space: SpaceInfo | undefined) => string {
  const { t } = useTranslation();
  const me = useMe().data;
  const members = useMembers().data;
  return (space) => {
    if (!space || space.kind === "family") return t("spaces.familyHint");
    if (space.kind === "shared")
      return t("spaces.sharedWith", { names: space.members.map((m) => m.name).join(", ") });
    if (space.owner_user_id === me?.user.id)
      return t(me?.policy?.profile === "child" ? "spaces.mineChildHint" : "spaces.mineHint");
    const name = members?.find((m) => m.user_id === space.owner_user_id)?.name;
    return name ? t("spaces.privateOf", { name }) : t("spaces.private");
  };
}

/** Items (calendars, address books) by space: Mine first, then Family, shared and other spaces. */
export function useBySpace(): <T extends { space_id: string }>(
  items: T[],
) => { space: SpaceInfo; list: T[] }[] {
  const spaces = useSpaces().data ?? [];
  const of = useSpaceOf();
  const rank = (s: SpaceInfo) => ({ mine: 0, family: 1, shared: 2, other: 3 })[of(s.id).ownership];
  return (items) =>
    [...spaces]
      .sort((a, b) => rank(a) - rank(b))
      .map((space) => ({ space, list: items.filter((i) => i.space_id === space.id) }))
      .filter((g) => g.list.length > 0);
}

/** Rows under the name of the space each is in, so the rows need no mark. */
export function BySpace<T extends { space_id: string }>({
  items,
  children,
}: {
  items: T[];
  children: (item: T) => ReactNode;
}) {
  const id = useId();
  const groups = useBySpace()(items);
  const name = useSpaceName();
  const isMarked = useIsMarked();
  return groups.map(({ space, list }) => (
    <div key={space.id} data-space-group className="grid gap-1">
      <p
        id={`${id}-${space.id}`}
        className="flex min-w-0 items-center gap-2 px-3 text-sm text-muted-foreground"
      >
        {isMarked(space.id) && <SpaceIcon space={space} />}
        <span className="truncate">{name(space)}</span>
      </p>
      <ul aria-labelledby={`${id}-${space.id}`} className="grid gap-0.5">
        {list.map(children)}
      </ul>
    </div>
  ));
}

/** How many names the closed selector shows, over two lines at most when they are short. */
const NAMES_SHOWN = 4;

/**
 * The space selector, at the top of the sidebar: which spaces every app shows. Closed, it names the
 * selected ones, each with the icon its items wear (none for Mine). Open, picking a space switches to
 * it; ⌘ or Ctrl with the click or Enter, or a long press, adds it or takes it out. Hidden when the
 * member sees only one space.
 */
export function SpaceSelector() {
  const { t } = useTranslation();
  const selection = useSpaceSelection((e) => toast.error(errorMessage(e, t)));
  const { spaces, selected, unavailable: off } = selection;
  const name = useSpaceName();
  const audience = useAudience();
  const [creating, setCreating] = useState(false);
  const hint = useId();
  if (spaces.length < 2) return null;
  const more = selected.length - NAMES_SHOWN;
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          aria-label={`${t("spaces.shown")}: ${selected.map(name).join(", ")}`}
          className={cn(navRow, "h-auto min-h-14 w-full py-2")}
        >
          <span className="grid min-w-0 flex-1 gap-0.5">
            <span className="text-xs text-muted-foreground">{t("spaces.shown")}</span>
            <span className="flex min-w-0 flex-wrap items-center gap-x-3 font-medium text-foreground">
              {selected.slice(0, NAMES_SHOWN).map((s) => (
                <span key={s.id} className="flex min-w-0 items-center gap-1.5">
                  <SpaceIcon space={s} />
                  <span className="truncate">{name(s)}</span>
                </span>
              ))}
              {more > 0 && (
                <span className="shrink-0 text-muted-foreground">
                  {t("spaces.more", { count: more })}
                </span>
              )}
            </span>
          </span>
          <ChevronsUpDown className="size-4 shrink-0" aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="start"
          className="w-80 max-w-[calc(100vw-2rem)]"
          aria-describedby={hint}
        >
          <DropdownMenuLabel className="grid gap-0.5">
            <span>{t("spaces.showFrom")}</span>
            <span id={hint} className="text-xs font-normal text-muted-foreground">
              {off
                ? t("spaces.selectionUnavailable")
                : t(TOUCH ? "spaces.switchHintTouch" : "spaces.switchHint", { key: MOD })}
            </span>
          </DropdownMenuLabel>
          {spaces.map((s) => (
            <SpaceOption
              key={s.id}
              checked={selected.some((x) => x.id === s.id)}
              disabled={off}
              onSwitch={() => selection.showOnly(s.id)}
              onToggle={() => selection.toggle(s.id)}
            >
              <SpaceIcon space={s} slot />
              <span className="grid min-w-0 flex-1">
                <span className="truncate">{name(s)}</span>
                <span className="truncate text-xs text-muted-foreground">{audience(s)}</span>
              </span>
            </SpaceOption>
          ))}
          <DropdownMenuSeparator />
          {selected.length < spaces.length && (
            <DropdownMenuItem
              disabled={off}
              onSelect={(e) => {
                e.preventDefault();
                selection.selectAll();
              }}
            >
              <Layers /> {t("spaces.selectAll")}
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={() => setCreating(true)}>
            <Plus /> {t("spaces.newSpace")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {creating && <CreateSpaceDialog onClose={() => setCreating(false)} />}
    </>
  );
}

const LONG_PRESS_MS = 500;
/** How far a finger may slide before a press is a scroll. */
const PRESS_SLOP = 10;

/**
 * A space in the selector. Picking it switches to it and closes the menu; with ⌘ or Ctrl, or a long
 * press, it is added or taken out and the menu stays open to pick more.
 */
function SpaceOption({
  checked,
  disabled,
  onSwitch,
  onToggle,
  children,
}: {
  checked: boolean;
  disabled: boolean;
  onSwitch: () => void;
  onToggle: () => void;
  children: ReactNode;
}) {
  const press = useRef<{ timer: number; x: number; y: number } | null>(null);
  // The click that ends a long press isn't a pick.
  const held = useRef(false);
  const release = () => {
    if (press.current) window.clearTimeout(press.current.timer);
    press.current = null;
  };
  useEffect(() => () => window.clearTimeout(press.current?.timer), []);
  return (
    <DropdownMenuCheckboxItem
      checked={checked}
      disabled={disabled}
      className="[-webkit-touch-callout:none]"
      onSelect={onSwitch}
      onClick={(e) => {
        const wasHeld = held.current;
        held.current = false;
        if (!wasHeld && !e.metaKey && !e.ctrlKey) return;
        // Prevented, the menu doesn't take it as a pick: it stays open.
        e.preventDefault();
        if (!wasHeld) onToggle();
      }}
      onKeyDown={(e) => {
        held.current = false;
        if (!(e.metaKey || e.ctrlKey) || (e.key !== "Enter" && e.key !== " ")) return;
        e.preventDefault();
        if (!e.repeat) onToggle();
      }}
      onPointerDown={(e) => {
        release();
        held.current = false;
        if (e.pointerType === "mouse") return;
        const timer = window.setTimeout(() => {
          press.current = null;
          held.current = true;
          onToggle();
        }, LONG_PRESS_MS);
        press.current = { timer, x: e.clientX, y: e.clientY };
      }}
      onPointerMove={(e) => {
        const p = press.current;
        if (p && Math.hypot(e.clientX - p.x, e.clientY - p.y) > PRESS_SLOP) release();
      }}
      onPointerUp={release}
      onPointerCancel={release}
      onContextMenu={(e) => e.preventDefault()}
    >
      {children}
    </DropdownMenuCheckboxItem>
  );
}

/**
 * "Save to: Mine / Family" in forms, each with its icon (none for Mine), and a line that says where the item goes
 * and who will see it. `existing` for an item that is already somewhere (it isn't being added).
 */
export function SpacePicker({
  value,
  onChange,
  className,
  existing = false,
}: {
  value: Space;
  onChange: (v: Space) => void;
  className?: string;
  existing?: boolean;
}) {
  const { t } = useTranslation();
  const byWord = useSpaceByWord();
  const shared = useSharedSpaces().filter((sp) => sp.role === "edit");
  return (
    <fieldset className={cn("grid gap-2", className)}>
      <legend className="mb-2 text-sm font-medium">{t("spaces.saveTo")}</legend>
      <div className="grid grid-cols-2 gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
        {(["mine", "family"] as const).map((s) => (
          <button
            key={s}
            type="button"
            aria-pressed={value === s}
            onClick={() => onChange(s)}
            className={cn(
              "flex h-(--control-sm) items-center justify-center gap-2 rounded-full text-sm font-medium transition-colors",
              value === s
                ? "bg-foreground text-background"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <SpaceIcon space={byWord(s)} className="text-current" />
            {t(`spaces.${s}`)}
          </button>
        ))}
      </div>
      {shared.length > 0 && (
        <div className="flex flex-wrap gap-1">
          {shared.map((sp) => (
            <button
              key={sp.id}
              type="button"
              aria-pressed={value === sp.id}
              onClick={() => onChange(sp.id)}
              className={cn(
                "flex h-(--control-sm) max-w-full items-center gap-1.5 rounded-full pr-4 pl-2.5 text-xs font-medium ring-1 ring-border transition-colors",
                value === sp.id
                  ? "bg-foreground text-background"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <SpaceIcon space={sp} className="text-current" />
              <span className="truncate">{spaceLabel(sp)}</span>
            </button>
          ))}
        </div>
      )}
      <AddingTo space={value} existing={existing} />
    </fieldset>
  );
}

/** "Adding to Parents · Shared with Olivier, Léa": where a new item goes and who will see it. */
export function AddingTo({
  space,
  existing = false,
  className,
}: {
  space: Space;
  existing?: boolean;
  className?: string;
}) {
  const { t } = useTranslation();
  const found = useSpaceByWord()(space);
  const label = useSpaceLabel();
  const audience = useAudience();
  if (!found) return null;
  return (
    <p
      data-adding-to
      className={cn(
        "flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-xs text-muted-foreground",
        className,
      )}
    >
      {!existing && <span>{t("spaces.addingTo")} </span>}
      <SpaceIcon space={found} />
      <span>
        <span className="font-medium text-foreground">{label(space)}</span> · {audience(found)}
      </span>
    </p>
  );
}

/** The space something goes to, as one select: where `SpacePicker` has no room. */
export function SpaceSelect({
  id,
  value,
  onChange,
  className,
}: {
  id: string;
  value: Space;
  onChange: (space: Space) => void;
  className?: string;
}) {
  const spaces = useSpaces().data ?? [];
  const word = useSpaceWord();
  const of = useSpaceOf();
  const name = useSpaceName();
  const audience = useAudience();
  const rank = (s: SpaceInfo) => ["mine", "family", "shared"].indexOf(of(s.id).ownership);
  const choices = spaces
    .filter((s) => s.role === "edit" && of(s.id).ownership !== "other")
    .sort((a, b) => rank(a) - rank(b));
  const found = useSpaceByWord()(value);
  if (!found) return null;
  return (
    <Select value={found.id} onValueChange={(v) => onChange(word(v))}>
      <SelectTrigger id={id} className={className}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {choices.map((s) => (
          <SelectItem key={s.id} value={s.id}>
            <SpaceIcon space={s} slot />
            <span className="truncate">
              {name(s)} · {audience(s)}
            </span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

type ShareItem = { kind: ShareKind; id: string; name: string; spaceId: string };

/** What the mark of a space opens: its name, who sees it, and what a member can do from there. */
function SpaceCard({
  space,
  onShare,
  onDone,
}: {
  space: SpaceInfo;
  /** Open the share dialog of the item the mark is on, when the member may move it. */
  onShare?: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const selection = useSpaceSelection((e) => toast.error(errorMessage(e, t)));
  const only = selection.selected.length === 1 && selection.selected[0]?.id === space.id;
  return (
    <div className="grid gap-1">
      {selection.spaces.length > 1 && !selection.unavailable && (
        <Button
          variant="ghost"
          className="h-(--control-sm) justify-start"
          onClick={() => {
            if (only) selection.reset();
            else selection.showOnly(space.id);
            onDone();
          }}
        >
          {only ? <Layers /> : <Filter />}
          {t(only ? "spaces.showDefault" : "spaces.onlyThis")}
        </Button>
      )}
      {onShare && space.role === "edit" && (
        <Button
          variant="ghost"
          className="h-(--control-sm) justify-start"
          onClick={() => {
            onDone();
            onShare();
          }}
        >
          <Share2 />
          {t("spaces.moveOrShare")}
        </Button>
      )}
    </div>
  );
}

/**
 * The space an item is in, right after its title: the space's icon, and its name with `name` (an
 * item's own view). The member's own items have nothing to see, only the space for screen readers,
 * and so does every item while a single space is selected (`useIsMarked`).
 * The accessible name always gives the space and who sees it.
 *
 * Inside a button or a link it is a picture (`still`), and the item's menu opens the card (see
 * `useSpaceCard`); elsewhere it is a button that opens the card, with "Move or share…" when it is
 * given the `item`. It has the color of `className`: `text-current` on a selected tab.
 */
export function SpaceMark({
  spaceId,
  name: named = false,
  still = false,
  item,
  className,
}: {
  spaceId: string | null | undefined;
  name?: boolean;
  still?: boolean;
  item?: Omit<ShareItem, "spaceId">;
  className?: string;
}) {
  const { space } = useSpaceOf()(spaceId);
  const marked = useIsMarked()(spaceId);
  const nameOf = useSpaceName();
  const audience = useAudience();
  const [open, setOpen] = useState(false);
  const [sharing, setSharing] = useState(false);
  // Nothing to say while spaces load, or for a space the member no longer sees.
  if (!space) return null;
  const name = nameOf(space);
  const label = `${name} · ${audience(space)}`;
  const body = (
    <>
      <SpaceIcon space={space} className="text-current" />
      {named && <span className="truncate text-xs">{name}</span>}
    </>
  );
  const look = cn(
    "inline-flex min-w-0 items-center gap-1.5 text-muted-foreground",
    named ? "shrink" : "shrink-0",
    className,
  );
  if (!marked) return <span role="img" aria-label={label} data-space-mark className="sr-only" />;
  if (still)
    return (
      <Tooltip>
        <TooltipTrigger asChild>
          <span role="img" aria-label={label} data-space-mark className={look}>
            {body}
          </span>
        </TooltipTrigger>
        <TooltipContent>{label}</TooltipContent>
      </Tooltip>
    );
  return (
    <>
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger
          aria-label={label}
          data-space-mark
          className={cn(
            look,
            "relative -m-1.5 rounded-full p-1.5 transition-colors after:absolute after:-inset-3 hover:bg-accent",
          )}
        >
          {body}
        </PopoverTrigger>
        <PopoverContent align="start" aria-label={name} className="rounded-2xl p-3">
          <div className="flex items-center gap-3 px-1">
            <SpaceBadge space={space} />
            <div className="min-w-0">
              <PopoverTitle className="truncate">{name}</PopoverTitle>
              <PopoverDescription className="text-xs">{audience(space)}</PopoverDescription>
            </div>
          </div>
          <SpaceCard
            space={space}
            onShare={item && (() => setSharing(true))}
            onDone={() => setOpen(false)}
          />
        </PopoverContent>
      </Popover>
      {sharing && item && (
        <ShareDialog item={{ ...item, spaceId: space.id }} onClose={() => setSharing(false)} />
      )}
    </>
  );
}

/**
 * The card of an item's space from the item's menus, for items whose mark is inside a button:
 * an action ("Space: Parents") and the dialog it opens.
 */
export function useSpaceCard(): {
  action: (
    spaceId: string | null | undefined,
    onShare?: (() => void) | false,
  ) => ItemAction | undefined;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const of = useSpaceOf();
  const isMarked = useIsMarked();
  const name = useSpaceName();
  const audience = useAudience();
  const [open, setOpen] = useState<{ space: SpaceInfo; onShare?: () => void } | null>(null);
  return {
    action: (spaceId, onShare) => {
      const { space } = of(spaceId);
      if (!space) return undefined;
      return {
        label: t("spaces.spaceIs", { name: name(space) }),
        icon: isMarked(spaceId) ? SPACE_GLYPHS[iconOf(space)] : Layers,
        onSelect: () => setOpen({ space, onShare: onShare || undefined }),
      };
    },
    dialog: open && (
      <Dialog open onOpenChange={(o) => !o && setOpen(null)}>
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-3">
              <SpaceBadge space={open.space} />
              <span className="min-w-0 truncate">{name(open.space)}</span>
            </DialogTitle>
            <DialogDescription>{audience(open.space)}</DialogDescription>
          </DialogHeader>
          <SpaceCard space={open.space} onShare={open.onShare} onDone={() => setOpen(null)} />
        </DialogContent>
      </Dialog>
    ),
  };
}

/** A child's upload waiting for a guardian to share it with the Family. */
export function AwaitingMark({
  className,
  label = false,
}: {
  className?: string;
  label?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label={t("spaces.awaiting")}
          className={cn("inline-flex shrink-0 items-center gap-1 text-muted-foreground", className)}
        >
          <Clock className="size-3.5" aria-hidden />
          {label && <span className="text-xs">{t("spaces.awaiting")}</span>}
        </span>
      </TooltipTrigger>
      <TooltipContent>{t("spaces.awaitingHint")}</TooltipContent>
    </Tooltip>
  );
}

/** What can be shared, as the server names it. */
export type ShareKind =
  | "document"
  | "folder"
  | "photo"
  | "album"
  | "shopping_list"
  | "calendar"
  | "address_book"
  | "account"
  | "goal"
  | "invoice"
  | "subscription"
  | "inbox_item";

type Audience = "mine" | "family" | "some";

/**
 * "Share…" on an item: an action for its menus and the dialog it opens. Pass the item's kind,
 * id, name and current space.
 */
export function useShareAction(): {
  action: (item: ShareItem) => ItemAction;
  /** "Space: Parents": the card of the item's space, which leads to the same dialog. */
  space: (item: ShareItem) => ItemAction | undefined;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const [item, setItem] = useState<ShareItem | null>(null);
  const card = useSpaceCard();
  return {
    action: (it) => ({ label: t("spaces.share"), icon: Share2, onSelect: () => setItem(it) }),
    space: (it) => card.action(it.spaceId, () => setItem(it)),
    dialog: (
      <>
        {card.dialog}
        {item && <ShareDialog key={item.id} item={item} onClose={() => setItem(null)} />}
      </>
    ),
  };
}

/** Pick who sees an item: only me, everyone, or some people. */
export function ShareDialog({ item, onClose }: { item: ShareItem; onClose: () => void }) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = (useMembers().data ?? []).filter((m) => m.user_id !== me);
  const { ownership, space } = useSpaceOf()(item.spaceId);
  const byWord = useSpaceByWord();
  const spaceFor = useSpaceFor();
  const share = useShareItem();
  const [audience, setAudience] = useState<Audience>(
    ownership === "family" ? "family" : ownership === "shared" ? "some" : "mine",
  );
  const [picked, setPicked] = useState<string[]>(
    ownership === "shared" && space
      ? space.members.map((m) => m.user_id).filter((id) => id !== me)
      : [],
  );
  const busy = spaceFor.isPending || share.isPending;
  const names = members.filter((m) => picked.includes(m.user_id)).map((m) => m.name.split(" ")[0]);

  const submit = async () => {
    try {
      let target: Space = audience;
      if (audience === "some") {
        if (picked.length === 0) return;
        target = (await spaceFor.mutateAsync(picked)).id;
      }
      const r = await share.mutateAsync({ kind: item.kind, id: item.id, space: target });
      const waiting = audience !== "mine" && r.space_id === item.spaceId && ownership === "mine";
      toast.success(
        waiting
          ? t("spaces.shareWaiting")
          : t("spaces.shareDone", {
              who:
                audience === "mine"
                  ? t("spaces.you")
                  : audience === "family"
                    ? t("spaces.everyone")
                    : names.join(", "),
            }),
      );
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  const options: { key: Audience; hint: string }[] = [
    { key: "mine", hint: t("spaces.onlyMeHint") },
    { key: "family", hint: t("spaces.everyoneHint") },
    { key: "some", hint: t("spaces.someMembersHint") },
  ];
  const labels: Record<Audience, string> = {
    mine: t("spaces.onlyMe"),
    family: t("spaces.everyone"),
    some: t("spaces.someMembers"),
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("spaces.shareTitle", { name: item.name })}</DialogTitle>
            <DialogDescription>{t("spaces.shareHint")}</DialogDescription>
          </DialogHeader>
          <fieldset className="grid gap-2">
            <legend className="sr-only">{t("spaces.share")}</legend>
            {options.map(({ key, hint }) => (
              <button
                key={key}
                type="button"
                aria-pressed={audience === key}
                onClick={() => setAudience(key)}
                className={cn(
                  "flex items-center gap-3 rounded-2xl p-3 text-left ring-1 transition-colors",
                  audience === key
                    ? "bg-secondary ring-foreground"
                    : "ring-border hover:bg-secondary/60",
                )}
              >
                {key === "some" ? (
                  ownership === "shared" ? (
                    <SpaceIcon space={space} className="size-4" />
                  ) : (
                    <UsersRound className="size-4 shrink-0 text-muted-foreground" aria-hidden />
                  )
                ) : (
                  <SpaceIcon space={byWord(key)} slot className="size-4" />
                )}
                <span className="grid">
                  <span className="text-sm font-medium">{labels[key]}</span>
                  <span className="text-xs text-muted-foreground">{hint}</span>
                </span>
              </button>
            ))}
          </fieldset>
          {audience === "some" && (
            <fieldset className="grid gap-1">
              <legend className="mb-2 text-sm font-medium">{t("spaces.members")}</legend>
              {members.map((m) => {
                const id = `share-${m.user_id}`;
                return (
                  <label
                    key={m.user_id}
                    htmlFor={id}
                    className="flex min-h-11 cursor-pointer items-center gap-3 rounded-row px-2 hover:bg-secondary/60"
                  >
                    <Checkbox
                      id={id}
                      checked={picked.includes(m.user_id)}
                      onCheckedChange={(c) =>
                        setPicked((p) => (c ? [...p, m.user_id] : p.filter((x) => x !== m.user_id)))
                      }
                    />
                    <UserRound className="size-4 text-muted-foreground" aria-hidden />
                    <span className="text-sm">{m.name}</span>
                  </label>
                );
              })}
              {picked.length === 0 && (
                <p className="text-xs text-muted-foreground">{t("spaces.pickMembers")}</p>
              )}
            </fieldset>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("spaces.cancel")}
            </Button>
            <Button type="submit" disabled={busy || (audience === "some" && picked.length === 0)}>
              {t("spaces.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** Create a named space up front: a name, the people in it and what each may do. */
export function CreateSpaceDialog({
  onClose,
  onCreated,
}: {
  onClose: () => void;
  onCreated?: (space: SpaceInfo) => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = (useMembers().data ?? []).filter((m) => m.user_id !== me);
  const create = useCreateSpace();
  const [name, setName] = useState("");
  const [chosen, setIcon] = useState<SpaceIconName | null>(null);
  // The member's own icon is never shown: it is free to them.
  const others = (useSpaces().data ?? []).filter((s) => !me || s.owner_user_id !== me);
  const icon = chosen ?? leastUsedIcon(others);
  const [roles, setRoles] = useState<Record<string, "edit" | "read">>({});
  const picked = Object.keys(roles);

  const submit = async () => {
    if (!name.trim() || picked.length === 0) return;
    try {
      const sp = await create.mutateAsync({
        name: name.trim(),
        // What the picker shows is what is made.
        icon,
        members: picked.map((user_id) => ({ user_id, role: roles[user_id] ?? "edit" })),
      });
      toast.success(t("spaces.created"));
      onCreated?.(sp);
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("spaces.newSpaceTitle")}</DialogTitle>
            <DialogDescription>{t("spaces.newSpaceHint")}</DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="new-space-name">{t("spaces.name")}</Label>
            <Input
              id="new-space-name"
              value={name}
              maxLength={80}
              placeholder={t("spaces.newSpacePlaceholder")}
              onChange={(e) => setName(e.target.value)}
              autoFocus
            />
          </div>
          <IconPicker value={icon} onChange={setIcon} />
          <fieldset className="grid gap-1">
            <legend className="mb-2 text-sm font-medium">{t("spaces.members")}</legend>
            {members.map((m) => {
              const id = `new-space-${m.user_id}`;
              const role = roles[m.user_id];
              return (
                <div
                  key={m.user_id}
                  className="flex min-h-11 items-center gap-3 rounded-row px-2 hover:bg-secondary/60"
                >
                  <Checkbox
                    id={id}
                    checked={!!role}
                    onCheckedChange={(c) =>
                      setRoles((r) => {
                        const next = { ...r };
                        if (c) next[m.user_id] = "edit";
                        else delete next[m.user_id];
                        return next;
                      })
                    }
                  />
                  <label
                    htmlFor={id}
                    className="flex min-w-0 flex-1 cursor-pointer items-center gap-3"
                  >
                    <UserRound className="size-4 text-muted-foreground" aria-hidden />
                    <span className="truncate text-sm">{m.name}</span>
                  </label>
                  {role && (
                    <Select
                      value={role}
                      onValueChange={(v) =>
                        setRoles((r) => ({ ...r, [m.user_id]: v as "edit" | "read" }))
                      }
                    >
                      <SelectTrigger
                        aria-label={t("spaces.roleOf", { name: m.name })}
                        className="h-(--control-sm) w-auto rounded-full text-xs"
                      >
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="edit">{t("spaces.canEdit")}</SelectItem>
                        <SelectItem value="read">{t("spaces.canRead")}</SelectItem>
                      </SelectContent>
                    </Select>
                  )}
                </div>
              );
            })}
            {picked.length === 0 && (
              <p className="text-xs text-muted-foreground">{t("spaces.pickMembers")}</p>
            )}
          </fieldset>
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={onClose}>
              {t("spaces.cancel")}
            </Button>
            <Button
              type="submit"
              disabled={!name.trim() || picked.length === 0 || create.isPending}
            >
              {t("spaces.newSpaceTitle")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
