import { type Album, findAlbums, usePhotoImage } from "@homy/core";
import { ChevronDown, FolderPlus, Images } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { type ItemActions, ItemMenu, shownActions } from "@/components/item-menu";
import { PhotoPicture } from "@/components/photo-picture";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { TOUCH } from "@/lib/keys";
import { useSeen } from "@/lib/seen";
import { cn } from "@/lib/utils";

/** The value of "All photos" in the list. */
const ALL = "all";

/**
 * Which album the page shows: a button with its name, that opens every album in one list with a
 * search. `bar` is the one of the page bar: the album it opens starts at the top of the page.
 */
export function AlbumPicker({
  albums,
  value,
  onChange,
  onNew,
  actions,
  bar = false,
  place,
}: {
  albums: Album[];
  value: string | undefined;
  onChange: (id: string | undefined) => void;
  onNew: () => void;
  /** An album's context menu; `open` shows the album. */
  actions: (album: Album, open: () => void) => ItemActions;
  bar?: boolean;
  /** Where the member is in the album, under its name (a phone's bar). */
  place?: string;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  // Each opening starts anew, even while the last one fades out.
  const [opening, setOpening] = useState(0);
  // What to do once the list is closed: a dialog opened earlier would lose the focus to the button.
  const after = useRef<(() => void) | null>(null);
  const name = albums.find((a) => a.id === value)?.name ?? t("photos.timeline");

  const close = (then?: () => void) => {
    after.current = then ?? null;
    setOpen(false);
  };
  const show = (id: string | undefined) => {
    onChange(id);
    if (!bar) return close();
    window.scrollTo({ top: 0, behavior: "instant" });
    // The bar leaves: focus goes on from the title.
    close(() =>
      document.querySelector<HTMLElement>("main h1[data-focus-target]")?.focus({
        preventScroll: true,
      }),
    );
  };
  const menu = (a: Album): ItemActions =>
    shownActions(actions(a, () => show(a.id))).map((x) => ({
      ...x,
      onSelect: x.onSelect && (() => close(x.onSelect)),
    }));

  return (
    <Popover
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (o) setOpening((n) => n + 1);
      }}
    >
      <PopoverTrigger asChild>
        <Button
          ref={trigger}
          variant={bar ? "ghost" : "secondary"}
          aria-label={[`${t("photos.album")}: ${name}`, place].filter(Boolean).join(", ")}
          className={cn(
            "min-w-0 shrink justify-start",
            bar ? (place ? "px-1.5" : "px-3") : "max-w-full px-4",
          )}
        >
          {!place && <Images className="opacity-60" />}
          {place ? (
            <span className="grid min-w-0 text-left leading-tight">
              <span className="truncate">{name}</span>
              <span className="truncate text-xs font-normal text-muted-foreground first-letter:uppercase">
                {place}
              </span>
            </span>
          ) : (
            <span className="truncate">{name}</span>
          )}
          {!place && <ChevronDown className="size-4 opacity-60" />}
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        aria-label={t("photos.albums")}
        className="max-h-[min(30rem,var(--radix-popover-content-available-height))] w-88 max-w-[calc(100vw-1.5rem)] gap-0 overflow-hidden rounded-2xl p-0"
        onOpenAutoFocus={(e) => {
          if (!TOUCH) return;
          // The keyboard of a phone would cover the list: it waits for a tap on the field.
          e.preventDefault();
          (e.currentTarget as HTMLElement).focus();
        }}
        onCloseAutoFocus={(e) => {
          const then = after.current;
          if (!then) return;
          after.current = null;
          e.preventDefault();
          trigger.current?.focus({ preventScroll: true });
          then();
        }}
      >
        <AlbumList key={opening} albums={albums} value={value} onPick={show} menu={menu} />
        <div className="border-t p-2">
          <Button
            variant="ghost"
            className="w-full justify-start rounded-lg px-4"
            onClick={() => close(onNew)}
          >
            <FolderPlus />
            {t("photos.newAlbum")}
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  );
}

function AlbumList({
  albums,
  value,
  onPick,
  menu,
}: {
  albums: Album[];
  value: string | undefined;
  onPick: (id: string | undefined) => void;
  menu: (album: Album) => ItemActions;
}) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const searching = !!query.trim();
  const found = findAlbums(albums, query);
  // Opens on the album being shown, however far down it is.
  useEffect(() => {
    list.current?.querySelector("[data-checked=true]")?.scrollIntoView({ block: "center" });
  }, []);
  return (
    <Command
      shouldFilter={false}
      defaultValue={value ?? ALL}
      label={t("photos.searchAlbums")}
      className="min-h-0 flex-1 rounded-none! bg-transparent"
    >
      <CommandInput
        value={query}
        onValueChange={(q) => {
          setQuery(q);
          list.current?.scrollTo({ top: 0 });
        }}
        placeholder={t("photos.searchAlbums")}
      />
      <CommandList ref={list} label={t("photos.albums")} className="max-h-none min-h-0 flex-1">
        <CommandEmpty>{t("photos.noAlbumFound")}</CommandEmpty>
        <CommandGroup>
          {!searching && (
            <CommandItem value={ALL} data-checked={!value} onSelect={() => onPick(undefined)}>
              <Cover id={null} />
              {t("photos.timeline")}
            </CommandItem>
          )}
          {found.map(({ album: a, path, depth }) => (
            <ItemMenu key={a.id} actions={menu(a)}>
              <CommandItem
                value={a.id}
                data-checked={a.id === value}
                onSelect={() => onPick(a.id)}
                // Inside another album: set in, as far as the width allows. Found: its path says it.
                style={
                  searching ? undefined : { paddingLeft: `${0.75 + Math.min(depth, 4) * 1.25}rem` }
                }
              >
                <Cover id={a.cover_id ?? null} hash={a.cover_thumbhash} />
                <span className="min-w-0 flex-1">
                  <span className="flex items-center gap-1.5">
                    <span className="truncate">{a.name}</span>
                    <SpaceMark still spaceId={a.space_id} />
                  </span>
                  {searching && depth > 0 && (
                    <span className="block truncate text-xs text-muted-foreground">
                      {path.slice(0, -(a.name.length + 3))}
                    </span>
                  )}
                </span>
                {(a.photo_count > 0 || a.album_count === 0) && (
                  <span className="text-xs text-muted-foreground tabular-nums">
                    {a.photo_count}
                  </span>
                )}
              </CommandItem>
            </ItemMenu>
          ))}
        </CommandGroup>
      </CommandList>
    </Command>
  );
}

/** An album's cover, loaded once it is in sight. */
function Cover({ id, hash }: { id: string | null; hash?: string | null }) {
  const [ref, seen] = useSeen<HTMLSpanElement>();
  const img = usePhotoImage(seen ? id : null, true);
  return (
    <span
      ref={ref}
      className="relative grid size-9 shrink-0 place-items-center overflow-hidden rounded-md bg-secondary"
    >
      <PhotoPicture
        key={id}
        blob={img.data}
        hash={hash}
        fallback={<Images className="size-4 text-muted-foreground" strokeWidth={1.5} aria-hidden />}
      />
    </span>
  );
}
