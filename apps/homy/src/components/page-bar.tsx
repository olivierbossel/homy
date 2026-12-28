import { ArrowUp, ChevronDown, Loader2, type LucideIcon, Search, X } from "lucide-react";
import {
  type ReactNode,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { useMedia } from "@/lib/media";
import { useLeaving } from "@/lib/motion";
import { usePublishActions } from "@/lib/page-actions";
import { cn } from "@/lib/utils";
import { DropdownItems, type ItemActions, PageMenu, shownActions } from "./item-menu";
import { Button } from "./ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "./ui/dropdown-menu";
import { Input } from "./ui/input";

const SLOT_ID = "page-bar";

/** Where the bar of the current page goes: over the top of the page, without taking any room. */
export function PageBarSlot() {
  return (
    <div
      id={SLOT_ID}
      className="sticky top-[max(0.5rem,env(safe-area-inset-top))] z-20 h-0 print:hidden"
    />
  );
}

/** A page's action, shown in words in its header and in its bar. */
export interface PageAction {
  label: string;
  /** One word for the bar, where room is short. The full label stays its accessible name. */
  shortLabel?: string;
  icon: LucideIcon;
  onSelect?: () => void;
  /** Several ways to do it: the button opens a menu of them. */
  items?: ItemActions;
  /** Work is under way: the icon spins. */
  pending?: boolean;
  disabled?: boolean;
  /** Only in the bar: the page has it next to its content already. */
  barOnly?: boolean;
}

/** The page's own search field, which the bar opens too. */
export interface PageSearch {
  value: string;
  onChange: (value: string) => void;
  label: string;
  /** The field at the top of the page: it takes over once the results are shown there. */
  field: RefObject<HTMLInputElement | null>;
}

/**
 * The top of a page: its title and its actions. Once it has scrolled out of view, a slim bar keeps
 * the same tools at hand (DESIGN.md → Long pages). `children` are controls only the header shows.
 */
export function PageHeader({
  title,
  above,
  subtitle,
  beside,
  below,
  place,
  main,
  extra,
  actions = [],
  search,
  selecting,
  barTools,
  className,
  toolsClassName,
  children,
}: {
  title: string;
  /** Over the title (a path). */
  above?: ReactNode;
  /** Under the title (a count, a note). */
  subtitle?: ReactNode;
  /** Next to the title, level with the actions: which list the page shows. */
  beside?: ReactNode;
  /** A full row under the title and the actions (sections). */
  below?: ReactNode;
  /** Where the member is in the page, in the bar instead of the title: a word or a `PlaceMenu`. */
  place?: ReactNode;
  main?: PageAction | false | null;
  /** Another frequent action; on a phone the bar puts it in Options. */
  extra?: PageAction | false | null;
  /** What Options offers. */
  actions?: ItemActions;
  search?: PageSearch | false;
  /** Items are being picked: the bar shows how to stop. */
  selecting?: { label: string; onCancel: () => void } | false;
  /** Small controls only the bar shows, for something the header has another way. */
  barTools?: ReactNode;
  className?: string;
  toolsClassName?: string;
  children?: ReactNode;
}) {
  const header = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const tools = useRef<HTMLDivElement>(null);
  const [away, setAway] = useState(false);
  // Once the header is back the bar slides away, out of use already.
  const { value: shown } = useLeaving(away || null);
  usePublishActions(
    shownActions([
      ...[main, extra].map(
        (a) =>
          !!a && {
            label: a.label,
            icon: a.icon,
            onSelect: a.onSelect,
            items: a.items && shownActions(a.items),
            disabled: a.disabled || a.pending,
          },
      ),
      ...actions,
    ]),
  );
  // The header's own actions leave the keyboard and screen readers while the bar shows the same
  // ones, but never while one of them has focus.
  const [held, setHeld] = useState(false);

  useEffect(() => {
    const el = header.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => {
      if (!e) return;
      // Out of view above, not hidden or below.
      const gone = !e.isIntersecting && e.boundingClientRect.bottom <= 0;
      setHeld(!!tools.current?.contains(document.activeElement));
      setAway(gone);
    });
    io.observe(el);
    const box = tools.current;
    const left = (e: FocusEvent) => {
      if (!box?.contains(e.relatedTarget as Node | null)) setHeld(false);
    };
    box?.addEventListener("focusout", left);
    return () => {
      io.disconnect();
      box?.removeEventListener("focusout", left);
    };
  }, []);

  // Keyboard focus and sticky side panels stay clear of the bar (index.css).
  useLayoutEffect(() => {
    if (!away) return;
    document.documentElement.dataset.pageBar = "";
    return () => {
      delete document.documentElement.dataset.pageBar;
    };
  }, [away]);

  const toTop = (focus = true) => {
    const far = window.scrollY > window.innerHeight * 4;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (focus) heading.current?.focus({ preventScroll: true });
    window.scrollTo({ top: 0, behavior: far || still ? "instant" : "smooth" });
  };

  const slot = shown ? document.getElementById(SLOT_ID) : null;
  return (
    <header ref={header} className={cn("grid gap-4 px-2 pt-4 pb-2 lg:pt-10", className)}>
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div className="min-w-0">
          {above}
          <h1
            ref={heading}
            tabIndex={-1}
            data-focus-target
            className="text-4xl font-light tracking-tight first-letter:uppercase"
          >
            {title}
          </h1>
          {subtitle}
        </div>
        {beside && <div className="mr-auto flex min-w-0 items-center gap-1">{beside}</div>}
        <div
          ref={tools}
          inert={away && !held}
          className={cn("flex flex-wrap items-center gap-2", toolsClassName)}
        >
          {children}
          <PageMenu actions={actions} />
          {extra && !extra.barOnly && <ActionButton action={extra} variant="outline" />}
          {main && <ActionButton action={main} />}
        </div>
      </div>
      {below}
      {slot &&
        createPortal(
          <Bar
            place={place ?? title}
            main={main}
            extra={extra}
            actions={actions}
            search={search}
            selecting={selecting}
            tools={barTools}
            onTop={toTop}
            leaving={!away}
          />,
          slot,
        )}
    </header>
  );
}

function Bar({
  place,
  main,
  extra,
  actions,
  search,
  selecting,
  tools,
  onTop,
  leaving,
}: {
  place: ReactNode;
  main?: PageAction | false | null;
  extra?: PageAction | false | null;
  actions: ItemActions;
  search?: PageSearch | false;
  selecting?: { label: string; onCancel: () => void } | false;
  tools?: ReactNode;
  onTop: (focus?: boolean) => void;
  /** Sliding away: only to be seen, the header has the tools again. */
  leaving: boolean;
}) {
  const { t } = useTranslation();
  const phone = !useMedia("(min-width: 48rem)");
  const [finding, setFinding] = useState(false);
  const finder = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const field = search ? search.field : null;

  // Back at the top while typing: the page's own field goes on.
  useLayoutEffect(() => {
    if (!finding || leaving) return;
    const mine = input.current;
    return () => {
      // Once this change is on the page: until then the field may be `inert`.
      if (document.activeElement === mine)
        queueMicrotask(() => field?.current?.focus({ preventScroll: true }));
    };
  }, [finding, field, leaving]);

  const close = () => {
    setFinding(false);
    requestAnimationFrame(() => finder.current?.focus());
  };
  const { label, icon, onSelect, items } = extra || {};
  const more: ItemActions =
    phone && label
      ? [{ label, icon, onSelect, ...(items && { items: shownActions(items) }) }, ...actions]
      : actions;

  return (
    <div
      data-testid="page-bar"
      data-page-bar-tools
      data-leaving={leaving || undefined}
      inert={leaving}
      aria-hidden={leaving || undefined}
      // Slides down from above the window and back up. A transition, not an animation: turning
      // back halfway goes on from where the bar is. It leaves further than it came: at the top of
      // the page its place is lower, on a phone under the logo.
      className={cn(
        "panel-floating absolute inset-x-0 top-0 flex items-center gap-1 rounded-full p-1.5 moves",
        leaving
          ? "pointer-events-none -translate-y-[calc(100%+6rem+env(safe-area-inset-top))] opacity-0 lg:-translate-y-[calc(100%+2.5rem)]"
          : "motion-safe:starting:-translate-y-[calc(100%+1rem+env(safe-area-inset-top))] motion-safe:starting:opacity-0",
      )}
    >
      {search && finding ? (
        <search className="flex min-w-0 flex-1 items-center gap-1">
          <Input
            ref={input}
            type="search"
            autoFocus
            value={search.value}
            onChange={(e) => {
              search.onChange(e.target.value);
              // The results start at the top of the page.
              onTop(false);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                close();
              }
            }}
            aria-label={search.label}
            placeholder={search.label}
            className="min-w-0 flex-1 rounded-full px-4 [&::-webkit-search-cancel-button]:hidden"
          />
          <Button
            variant="ghost"
            size="icon"
            className="shrink-0"
            onClick={close}
            aria-label={t("nav.closeSearch")}
          >
            <X />
          </Button>
        </search>
      ) : (
        <>
          <Button
            variant="ghost"
            size="icon"
            className="shrink-0"
            onClick={() => onTop()}
            aria-label={t("nav.backToTop")}
          >
            <ArrowUp />
          </Button>
          <div className="flex min-w-0 flex-1 items-center">
            {typeof place === "string" ? (
              <span className="truncate text-sm font-medium first-letter:uppercase">{place}</span>
            ) : (
              place
            )}
          </div>
          {selecting ? (
            <Button variant="secondary" className="shrink-0" onClick={selecting.onCancel}>
              <X />
              {selecting.label}
            </Button>
          ) : (
            <>
              {tools}
              {search && (
                <Button
                  ref={finder}
                  variant="ghost"
                  size="icon"
                  className="shrink-0"
                  onClick={() => setFinding(true)}
                  aria-label={search.label}
                >
                  <Search />
                </Button>
              )}
              {extra && !phone && <ActionButton action={extra} variant="ghost" short />}
              <PageMenu actions={more} variant="ghost" />
              {main && <ActionButton action={main} short={phone} />}
            </>
          )}
        </>
      )}
    </div>
  );
}

function ActionButton({
  action: a,
  variant = "default",
  short,
}: {
  action: PageAction;
  variant?: "default" | "outline" | "ghost";
  short?: boolean;
}) {
  const Icon = a.icon;
  const word = (short && a.shortLabel) || a.label;
  const button = (
    <Button
      variant={variant}
      className="shrink-0"
      onClick={a.items ? undefined : a.onSelect}
      disabled={a.disabled}
      aria-label={word === a.label ? undefined : a.label}
    >
      {a.pending ? <Loader2 className="animate-spin" /> : <Icon />}
      {word}
    </Button>
  );
  if (!a.items) return button;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>{button}</DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownItems actions={shownActions(a.items)} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The place in the bar as a button that opens a menu of the other places (sections, lists). */
export function PlaceMenu({ label, items }: { label: string; items: ItemActions }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <PlaceButton label={label} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownItems actions={shownActions(items)} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The button a `PlaceMenu` or another picker of the bar opens from. */
export function PlaceButton({
  label,
  ...props
}: { label: string } & Omit<React.ComponentProps<typeof Button>, "children">) {
  return (
    <Button variant="ghost" {...props} className="min-w-0 shrink px-3">
      <span className="truncate first-letter:uppercase">{label}</span>
      <ChevronDown className="size-4 opacity-60" />
    </Button>
  );
}
