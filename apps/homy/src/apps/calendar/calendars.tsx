import {
  AGENT_ACCESS,
  type AgentAccess,
  type Calendar,
  type CalendarAccount,
  type Color,
  leastUsedColor,
  type Space,
  useAddIcsCalendar,
  useCalendarAccounts,
  useCalendars,
  useCanManageFamilyCalendars,
  useCreateCalendar,
  useDefaultSpace,
  useDeleteCalendar,
  useIsGuest,
  useSelectedSpaceIds,
  useSpaceOf,
  useSpaceWord,
  useSyncCalendarAccount,
  useUpdateCalendar,
} from "@homy/core";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import {
  AlertCircle,
  Bot,
  Download,
  Eye,
  EyeOff,
  Loader2,
  Plus,
  RefreshCw,
  Settings2,
  Share2,
  Trash2,
} from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorPicker, ColorSquare, colorStyle } from "@/components/color-picker";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { openShare } from "@/components/share/store";
import { AddingTo, BySpace, SpacePicker, useBySpace, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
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
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { AccountPicker, ExternalSection, IcsFields, RemotePicker } from "./external";
import { RemindersField } from "./reminders";

/** May I change this calendar's settings (not just hide it)? */
function useCanEdit(c: Calendar): boolean {
  const manager = useCanManageFamilyCalendars();
  const { ownership, space } = useSpaceOf()(c.space_id);
  return (ownership !== "family" && space?.role === "edit") || manager;
}

// ---------------------------------------------------------------- list

type Actions = {
  onSettings: (c: Calendar) => void;
  onImport: (c: Calendar) => void;
};

/** The calendars panel: each space's calendars, with show/hide and their actions. It is the legend of
 * the events' colors. */
export function CalendarList(actions: Actions) {
  const { t } = useTranslation();
  const cals = useCalendars();
  const [creating, setCreating] = useState(false);
  const [returned, setReturned] = useState<string | null>(null);
  const navigate = useNavigate();
  const search = useRouterState({
    select: (s) =>
      s.location.search as {
        calendarAccount?: string;
        calendarError?: string;
        meetingAccount?: string;
      },
  });
  // Back from Google's or Microsoft's sign-in page: pick the new account's calendars.
  useEffect(() => {
    if (!search.calendarAccount && !search.calendarError && !search.meetingAccount) return;
    if (search.meetingAccount) toast.success(t("calendar.meeting.connected"));
    if (search.calendarError)
      toast.error(t("calendar.external.error", { error: search.calendarError }));
    if (search.calendarAccount) {
      setReturned(search.calendarAccount);
      setCreating(true);
    }
    void navigate({ to: "/calendar", replace: true });
  }, [search.calendarAccount, search.calendarError, search.meetingAccount, navigate, t]);
  // Calendars of spaces that aren't selected stay out of the panel (settings still list them all).
  const shownSpaces = useSelectedSpaceIds();
  const shown = (cals.data ?? []).filter((c) => shownSpaces.has(c.space_id));

  return (
    <section className="panel grid gap-3 p-(--panel-pad) lg:self-start" aria-labelledby="cal-list">
      <div className="flex items-center justify-between gap-2 px-3">
        <h2 id="cal-list" className="text-lg font-medium">
          {t("calendar.calendars.title")}
        </h2>
        <Button
          variant="ghost"
          size="icon"
          className="size-(--control-sm) rounded-full"
          onClick={() => setCreating(true)}
          aria-label={t("calendar.calendars.new")}
        >
          <Plus />
        </Button>
      </div>
      {cals.isLoading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : (
        <BySpace items={shown}>{(c) => <CalendarRow key={c.id} c={c} {...actions} />}</BySpace>
      )}
      <NewCalendarDialog
        open={creating}
        accountId={returned}
        onClose={() => {
          setCreating(false);
          setReturned(null);
        }}
      />
    </section>
  );
}

function CalendarRow({ c, onSettings, onImport }: { c: Calendar } & Actions) {
  const { t } = useTranslation();
  const update = useUpdateCalendar();
  const sync = useSyncCalendarAccount();
  const [deleting, setDeleting] = useState(false);
  const guest = useIsGuest();
  const canEdit = useCanEdit(c);
  const toggle = () =>
    update.mutate(
      { id: c.id, hidden: !c.hidden },
      { onError: (e) => toast.error(errorMessage(e, t)) },
    );
  const actions: ItemActions = [
    { label: t("calendar.calendars.settings"), icon: Settings2, onSelect: () => onSettings(c) },
    {
      label: c.hidden ? t("calendar.calendars.show") : t("calendar.calendars.hide"),
      icon: c.hidden ? Eye : EyeOff,
      onSelect: toggle,
    },
    (!guest || canEdit) && {
      label: t("spaces.share"),
      icon: Share2,
      onSelect: () =>
        openShare({
          name: c.name,
          people:
            canEdit && !c.is_default
              ? { kind: "calendar", id: c.id, spaceId: c.space_id }
              : undefined,
          lists: { app: "calendar", ids: [c.id] },
        }),
    },
    !!c.account_id && {
      label: t("calendar.external.syncNow"),
      icon: RefreshCw,
      disabled: sync.isPending,
      onSelect: () => {
        if (!c.account_id) return;
        sync.mutate(c.account_id, {
          onSuccess: () => toast.success(t("calendar.external.synced")),
          onError: (e) => toast.error(errorMessage(e, t)),
        });
      },
    },
    c.source === "local" && {
      label: t("calendar.calendars.importInto"),
      icon: Download,
      onSelect: () => onImport(c),
    },
    canEdit &&
      !c.is_default && {
        label: t("calendar.calendars.delete"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () => setDeleting(true),
      },
  ];

  return (
    <li>
      <ItemMenu actions={actions}>
        <div
          className="group flex items-center gap-1 rounded-row pr-1 transition hover:bg-accent"
          data-testid="calendar-row"
        >
          <button
            type="button"
            onClick={toggle}
            aria-pressed={!c.hidden}
            aria-label={`${c.name}: ${c.hidden ? t("calendar.calendars.hidden") : t("calendar.calendars.shown")}`}
            className="flex min-h-(--control-sm) min-w-0 flex-1 items-center gap-3 rounded-row px-3 py-2 text-left"
          >
            <span
              style={colorStyle(c.color)}
              aria-hidden
              className={cn(
                "grid size-4 shrink-0 place-items-center rounded-[3px] ring-1 ring-inset",
                c.hidden ? "ring-input" : "bg-(--cal-bg) ring-(--cal-edge)",
              )}
            />
            <span className={cn("truncate", c.hidden && "text-muted-foreground")}>{c.name}</span>
            {c.sync_error && (
              <AlertCircle
                className="size-3.5 shrink-0 text-destructive"
                aria-label={t("calendar.external.syncError", { error: c.sync_error })}
              />
            )}
            {c.agent_access !== "none" && (
              <Bot
                className="size-3.5 shrink-0 text-muted-foreground"
                aria-label={t(`calendar.calendars.accessShort.${c.agent_access}`)}
              />
            )}
          </button>
          <ItemMenuButton
            actions={actions}
            label={`${t("calendar.calendars.more")}: ${c.name}`}
            className="size-(--control-sm) opacity-70 group-hover:opacity-100 pointer-coarse:opacity-100 focus-visible:opacity-100"
          />
        </div>
      </ItemMenu>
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

const SOURCES = ["local", "ics", "account"] as const;
type Source = (typeof SOURCES)[number];

function NewCalendarDialog({
  open,
  accountId,
  onClose,
}: {
  open: boolean;
  /** An account just connected (back from sign-in): open on its calendars. */
  accountId?: string | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const manager = useCanManageFamilyCalendars();
  const accounts = useCalendarAccounts().data;
  const create = useCreateCalendar();
  const addIcs = useAddIcsCalendar();
  const [source, setSource] = useState<Source>("local");
  const [account, setAccount] = useState<CalendarAccount | null>(null);
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const calendars = useCalendars().data ?? [];
  // Until the member picks one: the color that tells it best from the calendars they see.
  const [picked, setColor] = useState<Color | null>(null);
  const color = picked ?? leastUsedColor(calendars.map((c) => c.color));
  const preferred = useDefaultSpace();
  const initial = preferred === "family" && !manager ? "mine" : preferred;
  const [space, setSpace] = useState<Space>(initial);
  const [access, setAccess] = useState<AgentAccess>("write");

  useEffect(() => {
    if (!open) return;
    setSource("local");
    setAccount(null);
    setName("");
    setUrl("");
    setColor(null);
    setSpace(initial);
    setAccess("write");
  }, [open, initial]);
  // Back from sign-in: show that account's calendars once the accounts load.
  useEffect(() => {
    if (!open || !accountId) return;
    const a = accounts?.find((x) => x.id === accountId);
    if (a) {
      setSource("account");
      setAccount(a);
    }
  }, [open, accountId, accounts]);

  const submit = () => {
    if (!name.trim() || (source === "ics" && !url.trim())) {
      toast.error(t("validation.required"));
      return;
    }
    const done = {
      onSuccess: () => {
        toast.success(
          source === "ics" ? t("calendar.external.subscribed") : t("calendar.calendars.created"),
        );
        onClose();
      },
      onError: (e: unknown) => toast.error(errorMessage(e, t)),
    };
    if (source === "ics") addIcs.mutate({ url, name, color, space }, done);
    else create.mutate({ name, color, space, agent_access: access }, done);
  };
  const busy = create.isPending || addIcs.isPending;
  const external = source === "account";

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle>
            {account
              ? t("calendar.external.pick", { account: account.display })
              : t("calendar.calendars.new")}
          </DialogTitle>
        </DialogHeader>
        {account ? (
          <RemotePicker account={account} onDone={onClose} />
        ) : (
          <div className="grid gap-5">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-source`}>{t("calendar.calendars.source")}</Label>
              <Select value={source} onValueChange={(v) => setSource(v as Source)}>
                <SelectTrigger id={`${ids}-source`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {SOURCES.map((s) => (
                    <SelectItem key={s} value={s}>
                      {t(`calendar.calendars.sources.${s}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            {external && <AccountPicker onPick={setAccount} onCancel={onClose} />}
            {!external && (
              <form
                className="grid gap-5"
                onSubmit={(e) => {
                  e.preventDefault();
                  submit();
                }}
              >
                {source === "ics" && <IcsFields url={url} onUrl={setUrl} />}
                <div className="grid gap-2">
                  <Label htmlFor={`${ids}-name`}>{t("calendar.calendars.name")}</Label>
                  <Input
                    id={`${ids}-name`}
                    value={name}
                    autoFocus={source === "local"}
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
                {source === "local" && <AccessPicker value={access} onChange={setAccess} />}
                <DialogFooter>
                  <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
                    {t("calendar.cancel")}
                  </Button>
                  <Button type="submit" className="rounded-full" disabled={busy}>
                    {busy && <Loader2 className="animate-spin" />}
                    {source === "ics"
                      ? t("calendar.external.subscribe")
                      : t("calendar.calendars.create")}
                  </Button>
                </DialogFooter>
              </form>
            )}
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}

// ---------------------------------------------------------------- settings

export function CalendarSettingsDialog({
  c,
  onClose,
}: {
  c: Calendar | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const manager = useCanManageFamilyCalendars();
  const spaceOf = useSpaceOf();
  const spaceWord = useSpaceWord();
  const at = c ? spaceOf(c.space_id) : undefined;
  const canEdit = at ? (at.ownership !== "family" && at.space?.role === "edit") || manager : false;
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
    <Dialog open={!!c} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 pr-8 text-xl leading-tight font-medium">
            {c && <ColorSquare color={c.color} className="size-3" />}
            {c?.name}
          </DialogTitle>
          <DialogDescription>
            {c?.is_default
              ? t("calendar.calendars.defaultHint")
              : c &&
                [
                  t(`calendar.calendars.sources.${c.source}`),
                  c.read_only && t("calendar.external.readOnly"),
                ]
                  .filter(Boolean)
                  .join(" · ")}
          </DialogDescription>
        </DialogHeader>
        {c && (
          <DialogBody>
            {!canEdit && (
              <p className="text-sm text-muted-foreground">
                {t("calendar.calendars.familyOnlyAdmins")}
              </p>
            )}
            <ExternalSection c={c} />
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
                existing
                value={spaceWord(c.space_id)}
                onChange={(space) => save({ id: c.id, space })}
              />
            )}
            <AccessPicker
              value={c.agent_access as AgentAccess}
              disabled={!canEdit}
              onChange={(agent_access) => save({ id: c.id, agent_access })}
            />
            {!c.read_only && (
              <RemindersField
                label={t("calendar.reminders.defaults")}
                hint={t("calendar.reminders.defaultsHint")}
                value={c.default_reminders}
                disabled={!canEdit}
                onChange={(default_reminders) => save({ id: c.id, default_reminders })}
              />
            )}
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
          </DialogBody>
        )}
        <DeleteCalendarDialog
          c={deleting ? c : null}
          onClose={() => {
            setDeleting(false);
            onClose();
          }}
        />
      </DialogContent>
    </Dialog>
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
  const cals = (useCalendars().data ?? []).filter((c) => !c.read_only);
  const groups = useBySpace()(cals);
  const spaceName = useSpaceName();
  return (
    <div className={cn("grid content-start gap-2", className)}>
      <Label htmlFor={id}>{t("calendar.calendars.calendar")}</Label>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {groups.map((g) => (
            <SelectGroup key={g.space.id}>
              <SelectLabel>{spaceName(g.space)}</SelectLabel>
              {g.list.map((c) => (
                <SelectItem key={c.id} value={c.id}>
                  <ColorSquare color={c.color} />
                  {c.name}
                </SelectItem>
              ))}
            </SelectGroup>
          ))}
        </SelectContent>
      </Select>
      <AddingTo space={cals.find((c) => c.id === value)?.space_id ?? ""} />
    </div>
  );
}
