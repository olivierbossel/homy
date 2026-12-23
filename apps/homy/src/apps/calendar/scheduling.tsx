import {
  type CalendarEvent,
  type CalendarSettings,
  formatDate,
  type GuestAnswer,
  looksLikeEmail,
  MEETING_ACCOUNT,
  type MeetingProvider,
  type NewGuest,
  type Partstat,
  useAnswerEvent,
  useCalendarAccounts,
  useCalendarProviders,
  useCalendarSettings,
  useCreateMeeting,
  useCurrentHousehold,
  useDeleteCalendarAccount,
  useInvitations,
  useMeetingOptions,
  useMembers,
  useSetCalendarSettings,
} from "@homy/core";
import {
  Check,
  CircleHelp,
  Copy,
  ExternalLink,
  Loader2,
  MailWarning,
  Plus,
  Settings2,
  Video,
  X,
} from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Group, Toggle } from "@/components/settings-fields";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { errorMessage } from "@/lib/errors";
import { useOAuthSignIn } from "./external";

/** A guest as the editor holds them: an answer once the server knows them. */
export type GuestRow = NewGuest & { partstat?: Partstat; user_id?: string | null };

const inTauri = () => "__TAURI_INTERNALS__" in window;

async function openLink(url: string) {
  if (inTauri()) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } else window.open(url, "_blank", "noopener,noreferrer");
}

function PartstatBadge({ value }: { value?: Partstat }) {
  const { t } = useTranslation();
  if (!value) return null;
  const tone =
    value === "accepted"
      ? "bg-emerald-500/12 text-emerald-700 dark:text-emerald-300"
      : value === "declined"
        ? "bg-destructive/10 text-destructive"
        : "bg-muted text-muted-foreground";
  return (
    <Badge variant="secondary" className={`rounded-full font-normal ${tone}`}>
      {t(`calendar.guests.answers.${value}`)}
    </Badge>
  );
}

// ---------------------------------------------------------------- guests

/** The guests of an event: household members (invited in Homy) and other people (by email). */
export function GuestsField({
  value,
  onChange,
  organizer,
  readOnly = false,
  className,
}: {
  value: GuestRow[];
  onChange: (v: GuestRow[]) => void;
  readOnly?: boolean;
  /** Left out of the list: the organizer isn't their own guest. */
  organizer?: string | null;
  className?: string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [draft, setDraft] = useState("");
  const members = useMembers().data ?? [];
  const email = useCalendarProviders().data?.email ?? false;
  const isMember = (e: string) =>
    members.some((m) => m.email.toLowerCase() === e.trim().toLowerCase());

  const add = () => {
    const parts = draft
      .split(/[,;\s]+/)
      .map((p) => p.trim())
      .filter(Boolean);
    if (parts.length === 0) return;
    const bad = parts.find((p) => !looksLikeEmail(p));
    if (bad) {
      toast.error(t("calendar.guests.badEmail", { email: bad }));
      return;
    }
    const next = [...value];
    for (const p of parts) {
      const e = p.toLowerCase();
      if (e === organizer?.toLowerCase() || next.some((g) => g.email.toLowerCase() === e)) continue;
      next.push({ email: e, name: members.find((m) => m.email.toLowerCase() === e)?.name ?? "" });
    }
    onChange(next);
    setDraft("");
  };
  const remove = (e: string) => onChange(value.filter((g) => g.email !== e));
  const outside = value.some((g) => !isMember(g.email));

  return (
    <div className={`grid content-start gap-2 ${className ?? ""}`}>
      <Label htmlFor={`${id}-guest`}>{t("calendar.guests.title")}</Label>
      {value.length > 0 && (
        <ul className="grid gap-1" aria-label={t("calendar.guests.title")}>
          {value.map((g) => (
            <ItemMenu
              key={g.email}
              actions={[
                {
                  label: t("calendar.guests.copy"),
                  icon: Copy,
                  onSelect: () => void navigator.clipboard?.writeText(g.email),
                },
                !readOnly && {
                  label: t("calendar.guests.remove"),
                  icon: X,
                  destructive: true,
                  separated: true,
                  onSelect: () => remove(g.email),
                },
              ]}
            >
              <li className="flex min-h-11 items-center gap-3 rounded-xl px-3 hover:bg-muted/60">
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-sm">{g.name || g.email}</span>
                  {g.name && (
                    <span className="block truncate text-xs text-muted-foreground">{g.email}</span>
                  )}
                </span>
                {isMember(g.email) && (
                  <span className="text-xs text-muted-foreground">
                    {t("calendar.guests.member")}
                  </span>
                )}
                <PartstatBadge value={g.partstat} />
                {!readOnly && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    className="size-9 shrink-0 rounded-full"
                    aria-label={t("calendar.guests.removeOne", { email: g.email })}
                    onClick={() => remove(g.email)}
                  >
                    <X />
                  </Button>
                )}
              </li>
            </ItemMenu>
          ))}
        </ul>
      )}
      {!readOnly && (
        <div className="flex gap-2">
          <Input
            id={`${id}-guest`}
            list={`${id}-members`}
            type="email"
            inputMode="email"
            autoComplete="off"
            placeholder={t("calendar.guests.placeholder")}
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === ",") {
                e.preventDefault();
                add();
              }
            }}
            className="h-11 rounded-xl"
          />
          <datalist id={`${id}-members`}>
            {members
              .filter((m) => m.email.toLowerCase() !== organizer?.toLowerCase())
              .map((m) => (
                <option key={m.user_id} value={m.email}>
                  {m.name}
                </option>
              ))}
          </datalist>
          <Button
            type="button"
            variant="outline"
            className="h-11 shrink-0 rounded-full px-4"
            onClick={add}
            disabled={!draft.trim()}
          >
            <Plus />
            {t("calendar.guests.add")}
          </Button>
        </div>
      )}
      {outside && !email && !readOnly && (
        <p className="flex items-start gap-2 text-xs text-muted-foreground">
          <MailWarning className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          {t("calendar.guests.noEmail")}
        </p>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- meeting link

/** The event's video meeting: a link to join, or a menu to add one. */
export function MeetingField({
  value,
  onChange,
  title,
  startsAt,
  endsAt,
  className,
}: {
  value: string | null;
  onChange: (v: string | null) => void;
  title: string;
  startsAt?: string;
  endsAt?: string;
  className?: string;
}) {
  const { t } = useTranslation();
  const options = useMeetingOptions().data ?? [];
  const create = useCreateMeeting();
  const { signIn, pending } = useOAuthSignIn();
  const pid = useId();
  const [pasting, setPasting] = useState(false);
  const [pasted, setPasted] = useState("");

  const add = (provider: MeetingProvider) =>
    create.mutate(
      { provider, title, starts_at: startsAt ?? null, ends_at: endsAt ?? null },
      {
        onSuccess: (m) => onChange(m.url),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  if (value)
    return (
      <div className={`grid gap-2 ${className ?? ""}`}>
        <Label>{t("calendar.meeting.title")}</Label>
        <div className="flex min-h-11 items-center gap-2 rounded-xl border border-border px-3">
          <Video className="size-4 shrink-0 text-muted-foreground" aria-hidden />
          <span className="min-w-0 flex-1 truncate text-sm">{value}</span>
          <Button
            type="button"
            className="h-9 rounded-full px-4"
            onClick={() => void openLink(value)}
          >
            <ExternalLink />
            {t("calendar.meeting.join")}
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-9 rounded-full"
            aria-label={t("calendar.meeting.copy")}
            onClick={() => {
              void navigator.clipboard?.writeText(value);
              toast.success(t("calendar.meeting.copied"));
            }}
          >
            <Copy />
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-9 rounded-full"
            aria-label={t("calendar.meeting.remove")}
            onClick={() => onChange(null)}
          >
            <X />
          </Button>
        </div>
      </div>
    );

  if (pasting)
    return (
      <div className={`grid gap-2 ${className ?? ""}`}>
        <Label htmlFor={`${pid}-meeting-url`}>{t("calendar.meeting.pastePrompt")}</Label>
        <div className="flex gap-2">
          <Input
            id={`${pid}-meeting-url`}
            type="url"
            autoFocus
            placeholder="https://"
            value={pasted}
            onChange={(e) => setPasted(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                if (pasted.trim()) onChange(pasted.trim());
                setPasting(false);
              }
            }}
            className="h-11 rounded-xl"
          />
          <Button
            type="button"
            className="h-11 shrink-0 rounded-full px-4"
            disabled={!pasted.trim().startsWith("http")}
            onClick={() => {
              onChange(pasted.trim());
              setPasting(false);
            }}
          >
            {t("calendar.meeting.pasteAdd")}
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-11 shrink-0 rounded-full"
            aria-label={t("calendar.cancel")}
            onClick={() => setPasting(false)}
          >
            <X />
          </Button>
        </div>
      </div>
    );

  return (
    <div className={className}>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            type="button"
            variant="outline"
            className="h-11 rounded-full px-5"
            disabled={create.isPending || pending}
          >
            {create.isPending ? <Loader2 className="animate-spin" /> : <Video />}
            {t("calendar.meeting.add")}
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="min-w-56">
          <DropdownMenuLabel>{t("calendar.meeting.with")}</DropdownMenuLabel>
          {options.length === 0 && (
            <DropdownMenuItem disabled>{t("calendar.meeting.none")}</DropdownMenuItem>
          )}
          {options.map((o) => {
            const provider = o.provider as MeetingProvider;
            const name = t(`calendar.meeting.providers.${provider}`);
            const account = MEETING_ACCOUNT[provider];
            if (o.ready)
              return (
                <DropdownMenuItem key={provider} onSelect={() => add(provider)}>
                  {name}
                </DropdownMenuItem>
              );
            if (o.needs === "account" && account)
              return (
                <DropdownMenuItem
                  key={provider}
                  onSelect={() => signIn(account, undefined, { teams: provider === "teams" })}
                >
                  {t("calendar.meeting.connect", { provider: name })}
                </DropdownMenuItem>
              );
            return (
              <DropdownMenuItem key={provider} disabled>
                <span className="grid">
                  {name}
                  <span className="text-xs text-muted-foreground">
                    {t("calendar.meeting.notSetUp")}
                  </span>
                </span>
              </DropdownMenuItem>
            );
          })}
          <DropdownMenuSeparator />
          <DropdownMenuItem
            onSelect={() => {
              setPasted("");
              setPasting(true);
            }}
          >
            {t("calendar.meeting.paste")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}

// ---------------------------------------------------------------- answers

const ANSWERS: { value: GuestAnswer; icon: typeof Check }[] = [
  { value: "accepted", icon: Check },
  { value: "tentative", icon: CircleHelp },
  { value: "declined", icon: X },
];

/** Going? Yes / Maybe / No, for an event I'm invited to. */
export function AnswerButtons({
  id,
  current,
  className,
}: {
  id: string;
  current?: Partstat;
  className?: string;
}) {
  const { t } = useTranslation();
  const answer = useAnswerEvent();
  return (
    // biome-ignore lint/a11y/useSemanticElements: a group of toggle buttons, not a form fieldset
    <div
      role="group"
      aria-label={t("calendar.guests.going")}
      className={`flex flex-wrap gap-2 ${className ?? ""}`}
    >
      {ANSWERS.map(({ value, icon: Icon }) => (
        <Button
          key={value}
          type="button"
          variant={current === value ? "default" : "outline"}
          aria-pressed={current === value}
          className="h-10 rounded-full px-4"
          disabled={answer.isPending}
          onClick={() =>
            answer.mutate(
              { id, answer: value },
              { onError: (e) => toast.error(errorMessage(e, t)) },
            )
          }
        >
          <Icon />
          {t(`calendar.guests.reply.${value}`)}
        </Button>
      ))}
    </div>
  );
}

/** My guest row of an event, if I'm invited. */
export function myInvite(ev: CalendarEvent | undefined, userId: string | null | undefined) {
  return ev?.guests?.find((g) => !!userId && g.user_id === userId);
}

/** Invitations I haven't answered, with quick answers. */
export function InvitationsPanel({ onOpen }: { onOpen: (ev: CalendarEvent) => void }) {
  const { t, i18n } = useTranslation();
  const list = useInvitations().data ?? [];
  const answer = useAnswerEvent();
  if (list.length === 0) return null;
  const reply = (id: string, value: GuestAnswer) =>
    answer.mutate({ id, answer: value }, { onError: (e) => toast.error(errorMessage(e, t)) });
  return (
    <section className="panel grid gap-3 p-4 sm:p-6" aria-labelledby="cal-invitations">
      <h2 id="cal-invitations" className="px-3 text-lg font-medium">
        {t("calendar.invitations.title")}
      </h2>
      <ul className="grid gap-1">
        {list.map((ev) => {
          const actions: ItemActions = [
            {
              label: t("calendar.invitations.open"),
              icon: ExternalLink,
              onSelect: () => onOpen(ev),
            },
            ...ANSWERS.map(({ value, icon }) => ({
              label: t(`calendar.guests.reply.${value}`),
              icon,
              onSelect: () => reply(ev.id, value),
              separated: value === "accepted",
            })),
          ];
          const day = new Date(ev.starts_at);
          return (
            <ItemMenu key={ev.id} actions={actions}>
              <li className="flex items-center gap-2 rounded-xl px-3 py-2 hover:bg-muted/60">
                <button
                  type="button"
                  className="min-w-0 flex-1 text-left"
                  onClick={() => onOpen(ev)}
                >
                  <span className="block truncate font-medium">{ev.title}</span>
                  <span className="block truncate text-sm text-muted-foreground">
                    {formatDate(ev.starts_at.slice(0, 10), i18n.language)}
                    {!ev.all_day &&
                      ` · ${day.toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" })}`}
                    {ev.organizer_name || ev.organizer_email
                      ? ` · ${t("calendar.invitations.from", { name: ev.organizer_name || ev.organizer_email })}`
                      : ""}
                  </span>
                </button>
                <Button
                  variant="outline"
                  size="icon"
                  className="size-10 shrink-0 rounded-full"
                  aria-label={t("calendar.invitations.acceptOne", { title: ev.title })}
                  disabled={answer.isPending}
                  onClick={() => reply(ev.id, "accepted")}
                >
                  <Check />
                </Button>
                <ItemMenuButton
                  actions={actions}
                  label={t("calendar.invitations.actions", { title: ev.title })}
                />
              </li>
            </ItemMenu>
          );
        })}
      </ul>
    </section>
  );
}

// ---------------------------------------------------------------- settings

/** The gear in the Calendar header: the household's meeting providers. A link with
 * `?open=settings` opens it. */
export function CalendarSettingsButton({ initiallyOpen = false }: { initiallyOpen?: boolean }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(initiallyOpen);
  useEffect(() => {
    if (initiallyOpen) setOpen(true);
  }, [initiallyOpen]);
  return (
    <>
      <Button
        variant="outline"
        className="size-11 shrink-0 rounded-full"
        aria-label={t("calendar.settings.title")}
        onClick={() => setOpen(true)}
      >
        <Settings2 />
      </Button>
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent className="gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-md">
          <SheetHeader className="border-b border-border p-6">
            <SheetTitle>{t("calendar.settings.title")}</SheetTitle>
            <SheetDescription>{t("calendar.settings.hint")}</SheetDescription>
          </SheetHeader>
          <div className="p-6">
            <CalendarSettingsPanel />
          </div>
        </SheetContent>
      </Sheet>
    </>
  );
}

/** Which meeting providers the household offers: the owner and admins change it. */
export function CalendarSettingsPanel() {
  const { t } = useTranslation();
  const id = useId();
  const role = useCurrentHousehold()?.role;
  const canEdit = role === "owner" || role === "admin";
  const saved = useCalendarSettings().data;
  const providers = useCalendarProviders().data;
  const save = useSetCalendarSettings();
  const [s, setS] = useState<CalendarSettings | null>(null);
  const [jitsi, setJitsi] = useState("");
  useEffect(() => {
    if (saved) {
      setS(saved);
      setJitsi(saved.meetings.jitsi_url);
    }
  }, [saved]);
  if (!s) return null;
  const update = (next: CalendarSettings) => {
    setS(next);
    save.mutate(next, {
      onSuccess: (r) => {
        setJitsi(r.meetings.jitsi_url);
        toast.success(t("calendar.settings.saved"), { id: "calendar-settings" });
      },
      onError: (e) => {
        toast.error(errorMessage(e, t));
        if (saved) {
          setS(saved);
          setJitsi(saved.meetings.jitsi_url);
        }
      },
    });
  };
  const m = s.meetings;
  const set = (patch: Partial<CalendarSettings["meetings"]>) =>
    update({ ...s, meetings: { ...m, ...patch } });
  const serverNote = (ok: boolean | undefined) =>
    ok === false ? (
      <p className="mt-1 text-xs text-muted-foreground">{t("calendar.settings.notSetUp")}</p>
    ) : undefined;
  return (
    <div className="grid gap-8">
      {!canEdit && (
        <p className="text-sm text-muted-foreground">{t("calendar.settings.readOnly")}</p>
      )}
      <Group title={t("calendar.settings.meetings")}>
        <Toggle
          label={t("calendar.meeting.providers.jitsi")}
          hint={t("calendar.settings.jitsiHint")}
          checked={m.jitsi}
          disabled={!canEdit}
          onChange={(jitsi) => set({ jitsi })}
        />
        {m.jitsi && (
          <form
            className="grid gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              set({ jitsi_url: jitsi });
            }}
          >
            <Label htmlFor={`${id}-jitsi`}>{t("calendar.settings.jitsiUrl")}</Label>
            <div className="flex gap-2">
              <Input
                id={`${id}-jitsi`}
                value={jitsi}
                disabled={!canEdit}
                onChange={(e) => setJitsi(e.target.value)}
                className="h-11 rounded-xl"
              />
              {canEdit && jitsi !== m.jitsi_url && (
                <Button type="submit" className="h-11 rounded-full px-5">
                  {t("calendar.save")}
                </Button>
              )}
            </div>
          </form>
        )}
        <Toggle
          label={t("calendar.meeting.providers.google_meet")}
          hint={t("calendar.settings.accountHint", { account: "Google" })}
          note={serverNote(providers?.google)}
          checked={m.google_meet}
          disabled={!canEdit}
          onChange={(google_meet) => set({ google_meet })}
        />
        <Toggle
          label={t("calendar.meeting.providers.teams")}
          hint={t("calendar.settings.teamsHint")}
          note={serverNote(providers?.microsoft)}
          checked={m.teams}
          disabled={!canEdit}
          onChange={(teams) => set({ teams })}
        />
        <Toggle
          label={t("calendar.meeting.providers.zoom")}
          hint={t("calendar.settings.accountHint", { account: "Zoom" })}
          note={serverNote(providers?.zoom)}
          checked={m.zoom}
          disabled={!canEdit}
          onChange={(zoom) => set({ zoom })}
        />
      </Group>
      <ZoomAccounts />
      <Group title={t("calendar.settings.email")}>
        <p className="text-sm text-muted-foreground">
          {providers?.email ? t("calendar.settings.emailOn") : t("calendar.settings.emailOff")}
        </p>
      </Group>
    </div>
  );
}

/** My Zoom connection (it has no calendars, so it is managed here). */
function ZoomAccounts() {
  const { t } = useTranslation();
  const zoom = (useCalendarAccounts().data ?? []).filter((a) => a.provider === "zoom");
  const del = useDeleteCalendarAccount();
  if (zoom.length === 0) return null;
  return (
    <Group title={t("calendar.settings.zoomAccount")}>
      {zoom.map((a) => (
        <div key={a.id} className="flex items-center justify-between gap-3">
          <span className="min-w-0 truncate text-sm">{a.display}</span>
          <Button
            variant="outline"
            className="h-10 rounded-full px-4"
            disabled={del.isPending}
            onClick={() => del.mutate(a.id, { onError: (e) => toast.error(errorMessage(e, t)) })}
          >
            {t("calendar.settings.disconnect")}
          </Button>
        </div>
      ))}
    </Group>
  );
}
