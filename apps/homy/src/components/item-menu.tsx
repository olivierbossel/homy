import type { LucideIcon } from "lucide-react";
import { MoreHorizontal } from "lucide-react";
import { Fragment, type ReactElement, type ReactNode, useRef } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";
import { ColorSquare } from "./color-picker";
import { Button } from "./ui/button";
import {
  ContextMenu,
  ContextMenuCheckboxItem,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from "./ui/context-menu";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";

/** One thing a member can do to an item, shown in its context menu and its "…" menu. */
export interface ItemAction {
  label: string;
  /** Tells it from another action with the same label. */
  id?: string;
  icon?: LucideIcon;
  /** Shown instead of an icon: a person's picture, a flag in its color. */
  mark?: ReactNode;
  /** The square of a calendar or an address book, instead of an icon. */
  color?: string;
  /** The name of the group it is in, written once above the group (a space). */
  group?: string;
  onSelect?: () => void;
  /** Red, for actions that remove something. */
  destructive?: boolean;
  /** An on/off choice: ticked when on. */
  checked?: boolean;
  /** The menu stays open, to tick several. */
  keepOpen?: boolean;
  disabled?: boolean;
  /** A line above it, to set it apart (delete, usually). */
  separated?: boolean;
  /** Who sees the item: "Share…" and what goes with it, which have their place in every menu. */
  share?: boolean;
  /** A submenu instead of an action (an album to add to…). */
  items?: ItemAction[];
}

/** Actions with `false`, `null` or `undefined` left out, so callers can write `cond && {…}`. */
export type ItemActions = (ItemAction | false | null | undefined)[];

/**
 * The actions to show, in the order of every menu: what the item does, then sharing in a part of
 * its own, then what removes something. A member finds "Share…" at the same place in every app.
 */
export function shownActions(actions: ItemActions): ItemAction[] {
  const all = actions.filter((a): a is ItemAction => !!a);
  const removes = (a: ItemAction) => !!a.destructive && !a.share;
  const parts = [
    all.filter((a) => !a.share && !removes(a)),
    all.filter((a) => a.share).map((a, i) => ({ ...a, separated: i === 0 })),
    all.filter(removes),
  ];
  // Menus without sharing keep the lines they ask for.
  if (parts[1]?.length && parts[2]?.[0]) parts[2][0] = { ...parts[2][0], separated: true };
  // Never a line above the first one.
  return parts.flat().map((a, i) => (i === 0 && a.separated ? { ...a, separated: false } : a));
}

/**
 * Wrap an item so right click (desktop) or a long press (touch screens) opens a menu of its
 * actions. The child must accept a ref and props (a button, a li, a div…). Keyboard and
 * screen-reader users reach the same actions with `ItemMenuButton` or the item's own buttons.
 */
export function ItemMenu({
  actions,
  children,
  disabled,
  onOpenChange,
}: {
  actions: ItemActions;
  children: ReactElement;
  disabled?: boolean;
  onOpenChange?: (open: boolean) => void;
}) {
  const list = shownActions(actions);
  // A long press ends with a click on the item: it mustn't also open it. Only that one click,
  // and only after a touch: a right click ends without one, and the next click (an action
  // picked from the menu, then a button of the item) is the member's.
  const pointer = useRef("");
  const longPressAt = useRef(0);
  if (disabled || list.length === 0) return children;
  return (
    <ContextMenu
      modal={false}
      onOpenChange={(open) => {
        if (open) longPressAt.current = pointer.current === "touch" ? Date.now() : 0;
        onOpenChange?.(open);
      }}
    >
      {/* No iOS image callout or text selection on a long press. */}
      <ContextMenuTrigger
        asChild
        className="[-webkit-touch-callout:none]"
        onPointerDownCapture={(e) => {
          pointer.current = e.pointerType;
        }}
        onClickCapture={(e) => {
          // Only the item's own click: menus opened from it (portals) bubble here too.
          const own = e.currentTarget.contains(e.target as Node);
          if (own && Date.now() - longPressAt.current < 1000) {
            longPressAt.current = 0;
            e.preventDefault();
            e.stopPropagation();
          }
        }}
      >
        {children}
      </ContextMenuTrigger>
      {/* A click in the menu isn't one on what the item is in (a link on Today). */}
      <ContextMenuContent onClick={(e) => e.stopPropagation()}>
        <ContextItems actions={list} />
      </ContextMenuContent>
    </ContextMenu>
  );
}

function Mark({ action: a }: { action: ItemAction }) {
  if (a.mark) return a.mark;
  if (a.color) return <ColorSquare color={a.color} className="mx-[3px]" />;
  const Icon = a.icon;
  return Icon ? <Icon /> : null;
}

function ContextItems({ actions }: { actions: ItemAction[] }) {
  return actions.map((a, i) => (
    <Fragment key={a.id ?? a.label}>
      {a.separated && <ContextMenuSeparator />}
      {a.group && a.group !== actions[i - 1]?.group && (
        <ContextMenuLabel>{a.group}</ContextMenuLabel>
      )}
      <ContextEntry action={a} />
    </Fragment>
  ));
}

function ContextEntry({ action: a }: { action: ItemAction }) {
  const mark = <Mark action={a} />;
  const sub = a.items && shownActions(a.items);
  return sub ? (
    <ContextMenuSub>
      <ContextMenuSubTrigger disabled={a.disabled || sub.length === 0}>
        {mark}
        {a.label}
      </ContextMenuSubTrigger>
      <ContextMenuSubContent className="max-h-80">
        <ContextItems actions={sub} />
      </ContextMenuSubContent>
    </ContextMenuSub>
  ) : a.checked !== undefined ? (
    <ContextMenuCheckboxItem
      checked={a.checked}
      disabled={a.disabled}
      aria-description={a.group}
      onSelect={(e) => {
        if (a.keepOpen) e.preventDefault();
        a.onSelect?.();
      }}
    >
      {mark}
      {a.label}
    </ContextMenuCheckboxItem>
  ) : (
    <ContextMenuItem
      variant={a.destructive ? "destructive" : "default"}
      disabled={a.disabled}
      aria-description={a.group}
      onSelect={a.onSelect}
    >
      {mark}
      {a.label}
    </ContextMenuItem>
  );
}

/** The same actions behind a "…" button, for keyboard and screen-reader users. */
export function ItemMenuButton({
  actions,
  label,
  className,
  variant = "ghost",
}: {
  actions: ItemActions;
  /** What the button is for, e.g. "Actions for Milk". */
  label: string;
  className?: string;
  variant?: "ghost" | "outline";
}) {
  const list = shownActions(actions);
  if (list.length === 0) return null;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant={variant}
          size="icon-sm"
          aria-label={label}
          className={cn("shrink-0", className)}
        >
          <MoreHorizontal />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownItems actions={list} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * What a page can do besides its main action, behind one "…" in its header. The header shows the
 * main action in words; import, export, sync, settings and the like go here (DESIGN.md → Simple
 * first).
 */
export function PageMenu({
  actions,
  variant = "outline",
}: {
  actions: ItemActions;
  variant?: "outline" | "ghost";
}) {
  const { t } = useTranslation();
  return (
    <ItemMenuButton
      actions={actions}
      label={t("nav.options")}
      variant={variant}
      className="size-(--control)"
    />
  );
}

export function DropdownItems({ actions }: { actions: ItemAction[] }) {
  return actions.map((a, i) => (
    <Fragment key={a.id ?? a.label}>
      {a.separated && <DropdownMenuSeparator />}
      {a.group && a.group !== actions[i - 1]?.group && (
        <DropdownMenuLabel>{a.group}</DropdownMenuLabel>
      )}
      <DropdownEntry action={a} />
    </Fragment>
  ));
}

function DropdownEntry({ action: a }: { action: ItemAction }) {
  const mark = <Mark action={a} />;
  const sub = a.items && shownActions(a.items);
  return sub ? (
    <DropdownMenuSub>
      <DropdownMenuSubTrigger disabled={a.disabled || sub.length === 0}>
        {mark}
        {a.label}
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent className="max-h-80">
        <DropdownItems actions={sub} />
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  ) : a.checked !== undefined ? (
    <DropdownMenuCheckboxItem
      checked={a.checked}
      disabled={a.disabled}
      aria-description={a.group}
      onSelect={(e) => {
        if (a.keepOpen) e.preventDefault();
        a.onSelect?.();
      }}
    >
      {mark}
      {a.label}
    </DropdownMenuCheckboxItem>
  ) : (
    <DropdownMenuItem
      variant={a.destructive ? "destructive" : "default"}
      disabled={a.disabled}
      aria-description={a.group}
      onSelect={a.onSelect}
    >
      {mark}
      {a.label}
    </DropdownMenuItem>
  );
}
