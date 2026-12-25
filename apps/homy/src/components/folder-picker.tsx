import { type BrowsedFolder, type FolderSource, useFolderBrowser } from "@homy/core";
import {
  ArrowUp,
  Check,
  ChevronRight,
  Folder,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Loader2,
} from "lucide-react";
import { Fragment, type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ItemMenu } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

interface PickerProps {
  source: FolderSource;
  /** What the top of the folders is called: the storage's name, the email address… */
  topName: string;
  /** `false`: Homy's own folder is shown but can't be opened or chosen. */
  homyFolderAllowed?: boolean;
}

/** A folder's path, typed or picked in an explorer. */
export function FolderField({
  id,
  value,
  onChange,
  onType = onChange,
  placeholder,
  disabled,
  browseDisabled,
  inputClassName,
  ...picker
}: PickerProps & {
  id: string;
  value: string;
  /** A folder was picked; the top is an empty path. */
  onChange: (path: string) => void;
  /** Typed text, when it is handled differently. */
  onType?: (path: string) => void;
  placeholder?: string;
  disabled?: boolean;
  /** Not yet possible to look: the storage's address isn't filled in. */
  browseDisabled?: boolean;
  inputClassName?: string;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <div className="flex items-center gap-2">
      <Input
        id={id}
        value={value}
        onChange={(e) => onType(e.target.value)}
        placeholder={placeholder}
        disabled={disabled}
        autoComplete="off"
        className={cn("min-w-0 flex-1", inputClassName)}
      />
      <Button
        type="button"
        variant="outline"
        className="shrink-0 rounded-full"
        disabled={disabled || browseDisabled}
        onClick={() => setOpen(true)}
      >
        <FolderOpen aria-hidden /> {t("folderPicker.browse")}
      </Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent
          className="flex h-[85dvh] flex-col sm:h-[34rem] sm:max-h-[85dvh] sm:max-w-lg"
          onEscapeKeyDown={(e) => {
            // Escape leaves the naming of a new folder first.
            if ((e.target as HTMLElement).closest?.("[data-naming]")) e.preventDefault();
          }}
        >
          <Explorer
            {...picker}
            value={value}
            onCancel={() => setOpen(false)}
            onChoose={(path) => {
              onChange(path);
              setOpen(false);
            }}
          />
        </DialogContent>
      </Dialog>
    </div>
  );
}

function Explorer({
  source,
  topName,
  homyFolderAllowed = true,
  value,
  onChoose,
  onCancel,
}: PickerProps & {
  value: string;
  onChoose: (path: string) => void;
  onCancel: () => void;
}) {
  const { t, i18n } = useTranslation();
  const { listing, selected, select, go, error, retry, create } = useFolderBrowser(source, value);
  const [naming, setNaming] = useState(false);
  const list = useRef<HTMLUListElement>(null);
  /** Moving between folders by keyboard keeps the focus in the list. */
  const refocus = useRef(false);
  const touch = useRef(false);

  const open = (path: string) => {
    refocus.current = true;
    setNaming(false);
    create.reset();
    go(path);
  };
  useEffect(() => {
    if (!listing || !refocus.current) return;
    refocus.current = false;
    (list.current?.querySelector<HTMLElement>("[data-row]") ?? list.current)?.focus();
  }, [listing]);

  const crumbs = listing?.crumbs ?? [];
  const up = crumbs.length > 0 ? (crumbs.at(-2)?.path ?? "") : null;
  const blocked = (f: BrowsedFolder) => !homyFolderAllowed && !!f.homy;
  const folders = [...(listing?.folders ?? [])].sort((a, b) =>
    a.name.localeCompare(b.name, i18n.language, { numeric: true, sensitivity: "base" }),
  );
  const row = folders.find((f) => f.path === selected);
  // Without a selection, the folder being shown is the choice.
  const choice = !listing
    ? null
    : row
      ? row.selectable !== false && !blocked(row)
        ? row.path
        : null
      : listing.selectable !== false
        ? listing.path
        : null;

  // Up and down are the app's own (`data-arrow-nav`); left goes out of the folder.
  const onKeys = (e: KeyboardEvent<HTMLUListElement>) => {
    if ((e.key === "ArrowLeft" || e.key === "Backspace") && up !== null) {
      e.preventDefault();
      open(up);
    }
  };

  return (
    <>
      <DialogHeader>
        <DialogTitle>{t("folderPicker.title")}</DialogTitle>
        <DialogDescription className="sr-only">{topName}</DialogDescription>
      </DialogHeader>

      <div className="flex items-center gap-1">
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="shrink-0 rounded-full"
          aria-label={t("folderPicker.up")}
          disabled={up === null}
          onClick={() => up !== null && open(up)}
        >
          <ArrowUp />
        </Button>
        <nav
          aria-label={t("folderPicker.location")}
          className="flex min-w-0 flex-1 flex-wrap items-center gap-0.5 text-sm"
        >
          {[{ name: topName, path: "" }, ...crumbs].map((c, i, all) => (
            <Fragment key={c.path}>
              {i > 0 && (
                <ChevronRight className="size-3.5 shrink-0 text-muted-foreground" aria-hidden />
              )}
              <button
                type="button"
                aria-current={i === all.length - 1 ? "location" : undefined}
                onClick={() => open(c.path)}
                className={cn(
                  "flex max-w-48 items-center gap-1.5 rounded-lg px-1.5 py-1 hover:bg-accent",
                  i === all.length - 1 ? "font-medium" : "text-muted-foreground",
                )}
              >
                {i === 0 && <HardDrive className="size-4 shrink-0" aria-hidden />}
                <span className="truncate">{c.name}</span>
              </button>
            </Fragment>
          ))}
        </nav>
        {source.create && listing && listing.selectable !== false && !naming && (
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="shrink-0 rounded-full"
            aria-label={t("folderPicker.newFolder")}
            title={t("folderPicker.newFolder")}
            onClick={() => setNaming(true)}
          >
            <FolderPlus />
          </Button>
        )}
      </div>

      {naming && (
        <NewFolder
          pending={create.isPending}
          error={create.error ? errorMessage(create.error, t) : null}
          onCancel={() => {
            setNaming(false);
            create.reset();
          }}
          onCreate={(name) =>
            create.mutate(name, {
              onSuccess: () => {
                refocus.current = true;
                setNaming(false);
              },
            })
          }
        />
      )}

      <div className="min-h-0 flex-1 overflow-y-auto rounded-xl bg-secondary/50 p-1">
        {error ? (
          <div role="alert" className="grid h-full place-content-center gap-3 p-4 text-center">
            <p className="text-sm text-muted-foreground">{errorMessage(error, t)}</p>
            <Button
              type="button"
              variant="outline"
              className="mx-auto rounded-full"
              onClick={retry}
            >
              {t("folderPicker.retry")}
            </Button>
          </div>
        ) : !listing ? (
          <div className="grid gap-1" aria-busy>
            {["w-2/3", "w-1/2", "w-3/5", "w-2/5"].map((w) => (
              <div key={w} className="flex h-11 items-center px-3">
                <Skeleton className={cn("h-4", w)} />
              </div>
            ))}
          </div>
        ) : (
          <>
            <ul
              ref={list}
              tabIndex={-1}
              aria-label={t("folderPicker.list")}
              onKeyDown={onKeys}
              data-arrow-nav="rows"
              className="focus-inset grid gap-0.5"
            >
              {folders.map((f) => {
                const off = blocked(f);
                const on = f.path === selected;
                return (
                  <ItemMenu
                    key={f.path}
                    disabled={off}
                    actions={[
                      !f.leaf && {
                        label: t("folderPicker.openAction"),
                        icon: FolderOpen,
                        onSelect: () => open(f.path),
                      },
                      f.selectable !== false && {
                        label: t("folderPicker.choose"),
                        icon: Check,
                        onSelect: () => onChoose(f.path),
                      },
                    ]}
                  >
                    <li
                      className={cn(
                        "flex items-center rounded-lg hover:bg-accent/70",
                        on && "bg-primary/15 hover:bg-primary/20",
                        off && "opacity-50 hover:bg-transparent",
                      )}
                    >
                      <button
                        type="button"
                        data-row
                        disabled={off}
                        aria-pressed={on}
                        onPointerDown={(e) => {
                          touch.current = e.pointerType === "touch";
                        }}
                        // A finger has no double tap to open with: a tap opens.
                        onClick={() =>
                          touch.current && !f.leaf ? open(f.path) : select(on ? null : f.path)
                        }
                        onDoubleClick={() => !f.leaf && open(f.path)}
                        onKeyDown={(e) => {
                          touch.current = false;
                          if ((e.key !== "Enter" && e.key !== "ArrowRight") || f.leaf) return;
                          e.preventDefault();
                          open(f.path);
                        }}
                        className="flex h-11 min-w-0 flex-1 items-center gap-2.5 rounded-lg px-3 text-left"
                      >
                        <Folder className="size-5 shrink-0 text-primary/80" aria-hidden />
                        <span className="truncate">{f.name}</span>
                        {f.homy && (
                          <span className="ml-auto shrink-0 text-xs text-muted-foreground">
                            {t("folderPicker.homy")}
                          </span>
                        )}
                      </button>
                      {!off && !f.leaf && (
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          className="mr-1 shrink-0 rounded-full"
                          aria-label={t("folderPicker.open", { name: f.name })}
                          onClick={() => open(f.path)}
                        >
                          <ChevronRight />
                        </Button>
                      )}
                    </li>
                  </ItemMenu>
                );
              })}
            </ul>
            {(folders.length === 0 || !!listing.files) && (
              <p className="px-3 py-3 text-sm text-muted-foreground">
                {[
                  folders.length === 0 && t("folderPicker.empty"),
                  !!listing.files && t("folderPicker.files", { count: listing.files }),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </p>
            )}
          </>
        )}
      </div>

      <DialogFooter className="flex-col items-stretch gap-3 sm:items-center sm:justify-between">
        <p
          className="min-w-0 truncate text-sm sm:flex-1 text-muted-foreground"
          aria-live="polite"
          title={choice ?? undefined}
        >
          <span className="sr-only">{t("folderPicker.chosen")} </span>
          <span data-testid="folder-choice">
            {choice === null
              ? t("folderPicker.pick")
              : choice || t("folderPicker.everything", { name: topName })}
          </span>
        </p>
        <div className="flex shrink-0 justify-end gap-2">
          <Button type="button" variant="outline" onClick={onCancel}>
            {t("folderPicker.cancel")}
          </Button>
          <Button
            type="button"
            disabled={choice === null}
            onClick={() => choice !== null && onChoose(choice)}
          >
            {t("folderPicker.choose")}
          </Button>
        </div>
      </DialogFooter>
    </>
  );
}

function NewFolder({
  pending,
  error,
  onCreate,
  onCancel,
}: {
  pending: boolean;
  error: string | null;
  onCreate: (name: string) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.focus(), []);
  // One folder at a time: a slash would make several.
  const ok = !!name.trim() && !/[/\\]/.test(name) && !pending;
  return (
    <div className="grid gap-1.5">
      <div className="flex items-center gap-2">
        <Input
          ref={input}
          data-naming
          value={name}
          aria-label={t("folderPicker.newName")}
          placeholder={t("folderPicker.newFolder")}
          autoComplete="off"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              if (ok) onCreate(name.trim());
            } else if (e.key === "Escape") {
              onCancel();
            }
          }}
        />
        <Button type="button" variant="ghost" onClick={onCancel}>
          {t("folderPicker.cancel")}
        </Button>
        <Button type="button" disabled={!ok} onClick={() => onCreate(name.trim())}>
          {pending && <Loader2 className="animate-spin" />}
          {t("folderPicker.create")}
        </Button>
      </div>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </div>
  );
}
