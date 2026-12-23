import {
  AGENT_ACCESS,
  type AgentAccess,
  CALENDAR_COLORS,
  type Calendar,
  type CalendarColor,
  calendarHue,
  type Space,
  useCalendars,
  useCanManageFamilyCalendars,
  useCreateCalendar,
  useDeleteCalendar,
  useUpdateCalendar,
} from "@homy/core";
import {
  Bot,
  Eye,
  EyeOff,
  Loader2,
  Lock,
  MoreHorizontal,
  Plus,
  Settings2,
  Trash2,
  Upload,
  Users,
} from "lucide-react";
import { type CSSProperties, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { SpacePicker } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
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
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { RemindersField } from "./reminders";

/** CSS variables `--cal-bg` and `--cal-ink` for a calendar color, themed by `--cal-*` tokens. */
export function calStyle(color: string | null | undefined): CSSProperties {
  const h = calendarHue(color);
  return {
    "--cal-bg": `oklch(var(--cal-bg-l) var(--cal-bg-c) ${h})`,
    "--cal-ink": `oklch(var(--cal-ink-l) var(--cal-ink-c) ${h})`,
  } as CSSProperties;
}

export function CalendarDot({ color, className }: { color: string; className?: string }) {
  return (
    <span
      aria-hidden
      style={calStyle(color)}
      className={cn("size-2.5 shrink-0 rounded-full bg-(--cal-ink)", className)}
    />
  );
}

/** May I change this calendar's settings (not just hide it)? */
function useCanEdit(c: Calendar): boolean {
  const manager = useCanManageFamilyCalendars();
  return c.owner_id != null || manager;
}

// ---------------------------------------------------------------- list

type Actions = {
  onSettings: (c: Calendar) => void;
  onImport: (c: Calendar) => void;
};

/** The calendars panel: Family's then mine, each with show/hide and its actions. */
export function CalendarList({ onSettings, onImport }: Actions) {
  const { t } = useTranslation();
  const cals = useCalendars();
  const [creating, setCreating] = useState(false);
  const family = (cals.data ?? []).filter((c) => !c.owner_id);
  const mine = (cals.data ?? []).filter((c) => c.owner_id);

  return (
    <section className="panel grid gap-3 p-4 sm:p-6 lg:self-start" aria-labelledby="cal-list">
      <div className="flex items-center justify-between gap-2 px-3">
        <h2 id="cal-list" className="text-lg font-medium">
          {t("calendar.calendars.title")}
        </h2>
        <Button
          variant="ghost"
          size="icon"
          className="size-9 rounded-full"
          onClick={() => setCreating(true)}
          aria-label={t("calendar.calendars.new")}
        >
          <Plus />
        </Button>
      </div>
      {cals.isLoading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : (
        [
          { key: "family", icon: Users, list: family },
          { key: "mine", icon: Lock, list: mine },
        ].map(
          (g) =>
            g.list.length > 0 && (
              <div key={g.key} className="grid gap-0.5">
                <p className="flex items-center gap-1.5 px-3 text-xs font-medium text-muted-foreground uppercase">
                  <g.icon className="size-3" aria-hidden />
                  {t(`calendar.calendars.${g.key}`)}
                </p>
                <ul className="grid gap-0.5">
                  {g.list.map((c) => (
                    <CalendarRow key={c.id} c={c} onSettings={onSettings} onImport={onImport} />
                  ))}
                </ul>
              </div>
            ),
        )
      )}
      <NewCalendarDialog open={creating} onClose={() => setCreating(false)} />
    </section>
  );
}

function CalendarRow({ c, onSettings, onImport }: { c: Calendar } & Actions) {
  const { t } = useTranslation();
  const update = useUpdateCalendar();
  const [deleting, setDeleting] = useState(false);
  const canEdit = useCanEdit(c);
  const toggle = () =>
    update.mutate(
      { id: c.id, hidden: !c.hidden },
      { onError: (e) => toast.error(errorMessage(e, t)) },
    );
  const items = (
    Item: typeof DropdownMenuItem | typeof ContextMenuItem,
    Sep: typeof DropdownMenuSeparator | typeof ContextMenuSeparator,
  ) => (
    <>
      <Item onSelect={() => onSettings(c)}>
        <Settings2 />
        {t("calendar.calendars.settings")}
      </Item>
      <Item onSelect={toggle}>
        {c.hidden ? <Eye /> : <EyeOff />}
        {c.hidden ? t("calendar.calendars.show") : t("calendar.calendars.hide")}
      </Item>
      {c.source === "local" && (
        <Item onSelect={() => onImport(c)}>
          <Upload />
          {t("calendar.calendars.importInto")}
        </Item>
      )}
      {canEdit && !c.is_default && (
        <>
          <Sep />
          <Item variant="destructive" onSelect={() => setDeleting(true)}>
            <Trash2 />
            {t("calendar.calendars.delete")}
          </Item>
        </>
      )}
    </>
  );

  return (
    <li>
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div
            className="group flex items-center gap-1 rounded-2xl pr-1 transition hover:bg-accent"
            data-testid="calendar-row"
          >
            <button
              type="button"
              onClick={toggle}
              aria-pressed={!c.hidden}
              aria-label={`${c.name}: ${c.hidden ? t("calendar.calendars.hidden") : t("calendar.calendars.shown")}`}
              className="flex min-w-0 flex-1 items-center gap-3 rounded-2xl px-3 py-2 text-left"
            >
              <span
                style={calStyle(c.color)}
                aria-hidden
                className={cn(
                  "grid size-4 shrink-0 place-items-center rounded-[5px] ring-[1.5px] ring-(--cal-ink) ring-inset",
                  !c.hidden && "bg-(--cal-ink)",
                )}
              />
              <span className={cn("truncate", c.hidden && "text-muted-foreground")}>{c.name}</span>
              {c.agent_access !== "none" && (
                <Bot
                  className="size-3.5 shrink-0 text-muted-foreground"
                  aria-label={t(`calendar.calendars.accessShort.${c.agent_access}`)}
                />
              )}
            </button>
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-8 shrink-0 rounded-full opacity-70 group-hover:opacity-100"
                  aria-label={`${t("calendar.calendars.more")}: ${c.name}`}
                >
                  <MoreHorizontal />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                {items(DropdownMenuItem, DropdownMenuSeparator)}
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent>{items(ContextMenuItem, ContextMenuSeparator)}</ContextMenuContent>
      </ContextMenu>
      <DeleteCalendarDialog c={deleting ? c : null} onClose={() => setDeleting(false)} />
    </li>
  );
}

function DeleteCalendarDialog({ c, onClose }: { c: Calendar | null; onClose: () => void }) {
  const { t } = useTranslation();
  const del = useDeleteCalendar();
  return (
    <Dialog open={!!c} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {t("calendar.calendars.deleteConfirm", { name: c?.name ?? "" })}
          </DialogTitle>
          <DialogDescription>{t("calendar.calendars.deleteHint")}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("calendar.cancel")}
          </Button>
          <Button
            variant="destructive"
            className="rounded-full"
            disabled={del.isPending}
            onClick={() =>
              c &&
              del.mutate(c.id, {
                onSuccess: () => {
                  toast.success(t("calendar.calendars.deleted"));
                  onClose();
                },
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {t("calendar.calendars.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

// ---------------------------------------------------------------- fields

function ColorPicker({ value, onChange }: { value: string; onChange: (c: CalendarColor) => void }) {
  const { t } = useTranslation();
  return (
    <fieldset className="grid gap-2">
      <legend className="mb-2 text-sm font-medium">{t("calendar.calendars.color")}</legend>
      <div className="flex flex-wrap gap-2">
        {(Object.keys(CALENDAR_COLORS) as CalendarColor[]).map((k) => (
          <button
            key={k}
            type="button"
            style={calStyle(k)}
            aria-pressed={value === k}
            aria-label={t(`calendar.calendars.colors.${k}`)}
            onClick={() => onChange(k)}
            className={cn(
              "size-9 rounded-full bg-(--cal-ink) ring-offset-2 ring-offset-background transition focus-visible:outline-2 focus-visible:outline-ring",
              value === k && "ring-2 ring-foreground",
            )}
          />
        ))}
      </div>
    </fieldset>
  );
}

function AccessPicker({
  value,
  onChange,
  disabled,
}: {
  value: AgentAccess;
  onChange: (a: AgentAccess) => void;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="grid gap-2">
      <Label htmlFor={id} className="flex items-center gap-1.5">
        <Bot className="size-4" aria-hidden />
        {t("calendar.calendars.agent")}
      </Label>
      <Select value={value} onValueChange={(v) => onChange(v as AgentAccess)} disabled={disabled}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {AGENT_ACCESS.map((a) => (
            <SelectItem key={a} value={a}>
              {t(`calendar.calendars.access.${a}`)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <p className="text-xs text-muted-foreground">{t("calendar.calendars.agentHint")}</p>
    </div>
  );
}

const SOURCES = ["local", "caldav", "google", "microsoft", "ics"] as const;

function NewCalendarDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const manager = useCanManageFamilyCalendars();
  const create = useCreateCalendar();
  const [name, setName] = useState("");
  const [color, setColor] = useState<CalendarColor>("blue");
  const [space, setSpace] = useState<Space>(manager ? "family" : "mine");
  const [access, setAccess] = useState<AgentAccess>("read");

  useEffect(() => {
    if (!open) return;
    setName("");
    setColor("blue");
    setSpace(manager ? "family" : "mine");
    setAccess("read");
  }, [open, manager]);

  const submit = () => {
    if (!name.trim()) {
      toast.error(t("validation.required"));
      return;
    }
    create.mutate(
      { name, color, space, agent_access: access },
      {
        onSuccess: () => {
          toast.success(t("calendar.calendars.created"));
          onClose();
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t("calendar.calendars.new")}</DialogTitle>
        </DialogHeader>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-source`}>{t("calendar.calendars.source")}</Label>
            <Select value="local">
              <SelectTrigger id={`${ids}-source`} className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {SOURCES.map((s) => (
                  <SelectItem key={s} value={s} disabled={s !== "local"}>
                    {t(`calendar.calendars.sources.${s}`)}
                    {s !== "local" && (
                      <span className="text-muted-foreground">
                        · {t("calendar.calendars.soon")}
                      </span>
                    )}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-name`}>{t("calendar.calendars.name")}</Label>
            <Input
              id={`${ids}-name`}
              value={name}
              autoFocus
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          <ColorPicker value={color} onChange={setColor} />
          {manager ? (
            <SpacePicker value={space} onChange={setSpace} />
          ) : (
            <p className="text-sm text-muted-foreground">
              {t("spaces.mineHint")} {t("calendar.calendars.familyOnlyAdmins")}
            </p>
          )}
          <AccessPicker value={access} onChange={setAccess} />
          <DialogFooter>
            <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
              {t("calendar.cancel")}
            </Button>
            <Button type="submit" className="rounded-full" disabled={create.isPending}>
              {create.isPending && <Loader2 className="animate-spin" />}
              {t("calendar.calendars.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

// ---------------------------------------------------------------- settings

export function CalendarSettingsSheet({ c, onClose }: { c: Calendar | null; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const manager = useCanManageFamilyCalendars();
  const canEdit = c ? c.owner_id != null || manager : false;
  const update = useUpdateCalendar();
  const [name, setName] = useState("");
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    if (c) setName(c.name);
  }, [c]);

  const save = (body: Parameters<typeof update.mutate>[0]) =>
    update.mutate(body, {
      onSuccess: () => toast.success(t("calendar.calendars.saved")),
      onError: (e) => toast.error(errorMessage(e, t)),
    });

  return (
    <Sheet open={!!c} onOpenChange={(o) => !o && onClose()}>
      <SheetContent className="w-full gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-md">
        <SheetHeader className="px-6 pt-6">
          <SheetTitle className="flex items-center gap-2 pr-8 text-xl font-medium">
            {c && <CalendarDot color={c.color} className="size-3" />}
            {c?.name}
          </SheetTitle>
          <SheetDescription>
            {c?.is_default
              ? t("calendar.calendars.defaultHint")
              : c && t(`calendar.calendars.sources.${c.source}`)}
          </SheetDescription>
        </SheetHeader>
        {c && (
          <div className="grid gap-6 px-6 pb-8">
            {!canEdit && (
              <p className="text-sm text-muted-foreground">
                {t("calendar.calendars.familyOnlyAdmins")}
              </p>
            )}
            <form
              className="grid gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                if (name.trim() && name !== c.name) save({ id: c.id, name });
              }}
            >
              <Label htmlFor={`${ids}-name`}>{t("calendar.calendars.name")}</Label>
              <div className="flex gap-2">
                <Input
                  id={`${ids}-name`}
                  value={name}
                  disabled={!canEdit}
                  onChange={(e) => setName(e.target.value)}
                  className="h-11 rounded-xl"
                />
                <Button
                  type="submit"
                  className="h-11 rounded-full px-5"
                  disabled={!canEdit || !name.trim() || name === c.name || update.isPending}
                >
                  {t("calendar.calendars.save")}
                </Button>
              </div>
            </form>
            {canEdit && (
              <ColorPicker value={c.color} onChange={(color) => save({ id: c.id, color })} />
            )}
            {canEdit && manager && !c.is_default && (
              <SpacePicker
                value={c.owner_id ? "mine" : "family"}
                onChange={(space) => save({ id: c.id, space })}
              />
            )}
            <AccessPicker
              value={c.agent_access as AgentAccess}
              disabled={!canEdit}
              onChange={(agent_access) => save({ id: c.id, agent_access })}
            />
            <RemindersField
              label={t("calendar.reminders.defaults")}
              hint={t("calendar.reminders.defaultsHint")}
              value={c.default_reminders}
              disabled={!canEdit}
              onChange={(default_reminders) => save({ id: c.id, default_reminders })}
            />
            <Button
              variant="outline"
              className="h-11 w-fit rounded-full px-5"
              onClick={() => save({ id: c.id, hidden: !c.hidden })}
            >
              {c.hidden ? <Eye /> : <EyeOff />}
              {c.hidden ? t("calendar.calendars.show") : t("calendar.calendars.hide")}
            </Button>
            {canEdit && !c.is_default && (
              <Button
                variant="ghost"
                className="h-11 w-fit rounded-full px-5 text-destructive hover:text-destructive"
                onClick={() => setDeleting(true)}
              >
                <Trash2 />
                {t("calendar.calendars.delete")}
              </Button>
            )}
          </div>
        )}
        <DeleteCalendarDialog
          c={deleting ? c : null}
          onClose={() => {
            setDeleting(false);
            onClose();
          }}
        />
      </SheetContent>
    </Sheet>
  );
}

// ---------------------------------------------------------------- event field

/** The calendar an event goes to, grouped Family / Mine. */
export function CalendarPicker({
  value,
  onChange,
  className,
}: {
  value: string;
  onChange: (id: string) => void;
  className?: string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const cals = (useCalendars().data ?? []).filter((c) => c.source !== "ics");
  const groups = [
    { key: "family", list: cals.filter((c) => !c.owner_id) },
    { key: "mine", list: cals.filter((c) => c.owner_id) },
  ];
  return (
    <div className={cn("grid content-start gap-2", className)}>
      <Label htmlFor={id}>{t("calendar.calendars.calendar")}</Label>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {groups.map(
            (g) =>
              g.list.length > 0 && (
                <SelectGroup key={g.key}>
                  <SelectLabel>{t(`calendar.calendars.${g.key}`)}</SelectLabel>
                  {g.list.map((c) => (
                    <SelectItem key={c.id} value={c.id}>
                      <CalendarDot color={c.color} />
                      {c.name}
                    </SelectItem>
                  ))}
                </SelectGroup>
              ),
          )}
        </SelectContent>
      </Select>
      <p className="text-xs text-muted-foreground">
        {cals.find((c) => c.id === value)?.owner_id ? t("spaces.mineHint") : t("spaces.familyHint")}
      </p>
    </div>
  );
}
