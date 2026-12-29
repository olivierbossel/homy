import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useStore } from "zustand";
import { createStore } from "zustand/vanilla";
import { isoDay, localTimeZone } from "../format";
import { useCurrentHousehold } from "../hooks/households";
import { useApi, useSession } from "../provider";
import type { SpaceFilter } from "../spaces";
import { addDays } from "./calendar-layout";
import { useAppEnabled } from "./index";

export type Calendar = Schemas["Calendar"];
export type NewCalendar = Schemas["NewCalendar"];
export type UpdateCalendar = Schemas["UpdateCalendar"];
export type AgentAccess = Schemas["AgentAccess"];
export type CalendarEvent = Schemas["Event"];
export type Occurrence = Schemas["Occurrence"];
export type NewEvent = Schemas["NewEvent"];
export type UpdateEvent = Schemas["UpdateEvent"];

/** Simple repeat presets the event form offers. */
export const REPEATS = ["none", "daily", "weekly", "monthly", "yearly"] as const;
export type Repeat = (typeof REPEATS)[number];

/** The preset a rule matches, or `custom` for anything richer (imported rules). */
export function repeatOf(rrule: string | null | undefined): Repeat | "custom" {
  if (!rrule) return "none";
  const m = /^FREQ=(DAILY|WEEKLY|MONTHLY|YEARLY)$/.exec(rrule.trim().toUpperCase());
  return m ? (m[1]?.toLowerCase() as Repeat) : "custom";
}

export function rruleOf(repeat: Repeat): string | null {
  return repeat === "none" ? null : `FREQ=${repeat.toUpperCase()}`;
}

export const AGENT_ACCESS = ["none", "read", "write"] as const;

export const calendarKeys = {
  all: (hid: string | null) => ["calendar", hid] as const,
};

/** The calendars I can see: the Family's, then my own. */
export function useCalendars() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "calendars"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/calendars")),
  });
}

/** Whether I may create and change Family calendars: the owner and admins. */
export function useCanManageFamilyCalendars(): boolean {
  const role = useCurrentHousehold()?.role;
  return role === "owner" || role === "admin";
}

export function useCreateCalendar() {
  return useCalendarMutation(async (api, body: NewCalendar) =>
    unwrap(await api.POST("/api/calendars", { body })),
  );
}

export function useUpdateCalendar() {
  return useCalendarMutation(async (api, { id, ...body }: UpdateCalendar & { id: string }) =>
    unwrap(await api.PATCH("/api/calendars/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteCalendar() {
  return useCalendarMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/calendars/{id}", { params: { path: { id } } })),
  );
}

/** Calendar items between two days (inclusive, `YYYY-MM-DD`) in the device's time zone; `todo`: with
 * the tasks due. */
export function useCalendar(from: string, to: string, space: SpaceFilter = "all", todo = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const tz = localTimeZone();
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "range", from, to, tz, space, todo],
    enabled: on,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/events", {
          params: { query: { from, to, tz, space, ...(todo && { todo }) } },
        }),
      ),
    placeholderData: keepPreviousData,
  });
}

export function useEvent(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "event", id],
    queryFn: async () =>
      unwrap(await api.GET("/api/events/{id}", { params: { path: { id: id ?? "" } } })),
    enabled: !!id,
  });
}

function useCalendarMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      // An answered invitation leaves the Inbox too.
      void qc.invalidateQueries({ queryKey: ["inbox", hid] });
      return qc.invalidateQueries({ queryKey: calendarKeys.all(hid) });
    },
  });
}

export function useCreateEvent() {
  return useCalendarMutation(async (api, body: NewEvent) =>
    unwrap(await api.POST("/api/events", { body })),
  );
}

export function useUpdateEvent() {
  return useCalendarMutation(async (api, { id, ...body }: UpdateEvent & { id: string }) =>
    unwrap(await api.PATCH("/api/events/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteEvent() {
  return useCalendarMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/events/{id}", { params: { path: { id } } })),
  );
}

// ---------------------------------------------------------------- copy and paste

/** An event taken with Copy: its details, and the occurrence the member copied. */
export interface CopiedEvent {
  event: CalendarEvent;
  occurrence: Pick<Occurrence, "starts_at" | "ends_at" | "all_day" | "date" | "end_date">;
}

/** An event as one of its occurrences: its details, at that occurrence's time. */
export function eventAt({ event, occurrence: o }: CopiedEvent): CalendarEvent {
  return { ...event, starts_at: o.starts_at, ends_at: o.ends_at };
}

/**
 * The new event a paste makes, on a day (`YYYY-MM-DD`, at the time it was copied from) or at a time
 * (`YYYY-MM-DDTHH:MM`). As long as the original, but alone: it doesn't repeat and has no guests, who
 * would each get an invitation.
 */
export function pastedEvent(
  { event, occurrence: o }: CopiedEvent,
  at: string,
  calendarId: string | undefined,
): NewEvent {
  const [day = isoDay(), time] = at.split("T");
  let starts: Date;
  let ends: Date;
  if (o.all_day) {
    const more = Math.round((Date.parse(o.end_date) - Date.parse(o.date)) / 86_400_000);
    starts = new Date(`${day}T00:00`);
    ends = new Date(`${addDays(day, more + 1)}T00:00`);
  } else {
    const from = new Date(o.starts_at);
    starts = new Date(`${day}T${time ?? "00:00"}`);
    if (!time) starts.setHours(from.getHours(), from.getMinutes());
    ends = new Date(+starts + (+new Date(o.ends_at) - +from));
  }
  return {
    title: event.title,
    starts_at: starts.toISOString(),
    ends_at: ends.toISOString(),
    all_day: o.all_day,
    tz: localTimeZone(),
    location: event.location,
    notes: event.notes,
    reminders: event.reminders,
    meeting_url: event.meeting_url ?? null,
    rrule: null,
    ...(calendarId ? { calendar_id: calendarId } : { space: "mine" }),
  };
}

/** Kept in memory only, with the session it was copied in: nobody else on the device pastes it. */
const clipboard = createStore<{
  token: string | null;
  hid: string | null;
  copy: CopiedEvent;
} | null>(() => null);

/** The event Copy took last, if any. */
export function useCopiedEvent(): CopiedEvent | null {
  const token = useSession((s) => s.token);
  const hid = useSession((s) => s.householdId);
  const kept = useStore(clipboard);
  return kept && kept.token === token && kept.hid === hid ? kept.copy : null;
}

/** Read an occurrence with all the details of its event, to duplicate it. */
export function useReadEvent() {
  const api = useApi();
  return useMutation({
    mutationFn: async (o: Occurrence): Promise<CopiedEvent> => ({
      event: unwrap(await api.GET("/api/events/{id}", { params: { path: { id: o.ref_id } } })),
      occurrence: o,
    }),
  });
}

/** Read it too, and keep it to paste it on other days. */
export function useCopyEvent() {
  const read = useReadEvent();
  const token = useSession((s) => s.token);
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (o: Occurrence) => {
      const copy = await read.mutateAsync(o);
      clipboard.setState({ token, hid, copy }, true);
    },
  });
}

/** Skip one occurrence of a recurring event. */
export function useSkipOccurrence() {
  return useCalendarMutation(async (api, { id, startsAt }: { id: string; startsAt: string }) =>
    unwrap(
      await api.POST("/api/events/{id}/skip", {
        params: { path: { id } },
        body: { starts_at: startsAt },
      }),
    ),
  );
}

export function useImportIcs() {
  return useCalendarMutation(
    async (
      api,
      { file, filename, calendarId }: { file: Blob; filename: string; calendarId?: string },
    ) => {
      const form = new FormData();
      form.append("tz", localTimeZone());
      if (calendarId) form.append("calendar_id", calendarId);
      form.append("file", file, filename);
      return unwrap(
        await api.POST("/api/events/import", {
          // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
          body: form as any,
          bodySerializer: (b) => b as unknown as FormData,
        }),
      );
    },
  );
}

export function useCalendarFeed() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "feed"],
    queryFn: async () => unwrap(await api.GET("/api/calendar/feed")),
  });
}

/** Create or replace the private feed link; the token is only returned here. */
export function useRotateFeed() {
  return useCalendarMutation(async (api, _: undefined) =>
    unwrap(await api.POST("/api/calendar/feed")),
  );
}

export function useRevokeFeed() {
  return useCalendarMutation(async (api, _: undefined) =>
    unwrap(await api.DELETE("/api/calendar/feed")),
  );
}

/** Subscribe URL for a feed token on the given server. */
export function feedUrl(serverUrl: string, token: string): string {
  return `${serverUrl.replace(/\/$/, "")}/api/calendar/feed.ics?token=${encodeURIComponent(token)}`;
}

// ---------------------------------------------------------------- devices (CalDAV)

export type AppPassword = Schemas["ApiToken"];

/** CalDAV address devices sign in to; the user name is the member's email. */
export function davUrl(serverUrl: string): string {
  return `${serverUrl.replace(/\/$/, "")}/dav/`;
}

/** My app passwords: one per device or app that syncs my calendars over CalDAV. */
export function useAppPasswords() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "app-passwords"],
    queryFn: async () => unwrap(await api.GET("/api/calendar/app-passwords")),
  });
}

/** Create an app password; its secret is only returned here. */
export function useCreateAppPassword() {
  return useCalendarMutation(async (api, name: string) =>
    unwrap(await api.POST("/api/calendar/app-passwords", { body: { name } })),
  );
}

export function useRevokeAppPassword() {
  return useCalendarMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/calendar/app-passwords/{id}", { params: { path: { id } } })),
  );
}

// ---------------------------------------------------------------- external calendars

export type CalendarAccount = Schemas["CalendarAccount"];
export type RemoteCalendarEntry = Schemas["RemoteCalendarEntry"];
export type NewIcsCalendar = Schemas["NewIcsCalendar"];
export type AddRemoteCalendar = Schemas["AddRemoteCalendar"];
export type OAuthProvider = "google" | "microsoft" | "zoom";
/** The sign-in providers that have calendars. */
export type CalendarOAuthProvider = "google" | "microsoft";

/** Which sign-in providers this server is set up for (Google and Microsoft need app keys). */
export function useCalendarProviders() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "providers"],
    enabled: on,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () => unwrap(await api.GET("/api/calendar/providers")),
  });
}

/** My connected accounts (CalDAV, Google, Microsoft, ICS links). */
export function useCalendarAccounts() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "accounts"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/calendar/accounts")),
  });
}

/** The calendars of one account, and which of them are already in Homy. */
export function useRemoteCalendars(accountId: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "accounts", accountId, "calendars"],
    enabled: !!accountId,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/calendar/accounts/{id}/calendars", {
          params: { path: { id: accountId ?? "" } },
        }),
      ),
  });
}

export function useAddIcsCalendar() {
  return useCalendarMutation(async (api, body: NewIcsCalendar) =>
    unwrap(await api.POST("/api/calendar/accounts/ics", { body })),
  );
}

export function useAddRemoteCalendar() {
  return useCalendarMutation(
    async (api, { accountId, ...body }: AddRemoteCalendar & { accountId: string }) =>
      unwrap(
        await api.POST("/api/calendar/accounts/{id}/calendars", {
          params: { path: { id: accountId } },
          body,
        }),
      ),
  );
}

export function useSyncCalendarAccount() {
  return useCalendarMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/calendar/accounts/{id}/sync", { params: { path: { id } } })),
  );
}

/** Disconnect an account; its calendars and their events leave Homy. */
export function useDeleteCalendarAccount() {
  return useCalendarMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/calendar/accounts/{id}", { params: { path: { id } } })),
  );
}

/** Start a Google or Microsoft sign-in: returns the provider's page to open. */
export function useStartCalendarOAuth() {
  const api = useApi();
  return useMutation({
    mutationFn: async ({
      provider,
      ...body
    }: {
      provider: OAuthProvider;
      server_url: string;
      return_to: string;
      account_id?: string | null;
      /** Microsoft: also allow Teams meetings. */
      teams?: boolean;
    }) =>
      unwrap(
        await api.POST("/api/calendar/oauth/{provider}/start", {
          params: { path: { provider } },
          body,
        }),
      ),
  });
}

/** Where the provider sends the browser back when sign-in happens outside the app. */
export function oauthDoneUrl(serverUrl: string): string {
  return `${serverUrl.replace(/\/$/, "")}/api/calendar/oauth/done`;
}

// ---------------------------------------------------------------- guests and meetings

export type Guest = Schemas["Guest"];
export type NewGuest = Schemas["NewGuest"];
export type GuestAnswer = "accepted" | "tentative" | "declined";
export type Partstat = GuestAnswer | "needs-action";
export type CalendarSettings = Schemas["CalendarSettings"];
export type MeetingOption = Schemas["MeetingOption"];
export type MeetingProvider = "jitsi" | "google_meet" | "teams" | "zoom";
export const MEETING_PROVIDERS: MeetingProvider[] = ["jitsi", "google_meet", "teams", "zoom"];

/** The account a meeting provider needs (Jitsi needs none). */
export const MEETING_ACCOUNT: Record<MeetingProvider, OAuthProvider | null> = {
  jitsi: null,
  google_meet: "google",
  teams: "microsoft",
  zoom: "zoom",
};

/** Upcoming events I'm invited to and haven't answered. */
export function useInvitations() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "invitations"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/calendar/invitations")),
  });
}

export function useAnswerEvent() {
  return useCalendarMutation(async (api, { id, answer }: { id: string; answer: GuestAnswer }) =>
    unwrap(
      await api.POST("/api/events/{id}/answer", { params: { path: { id } }, body: { answer } }),
    ),
  );
}

/** The household's Calendar settings (meeting providers). */
export function useCalendarSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "settings"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/calendar/settings")),
  });
}

export function useSetCalendarSettings() {
  return useCalendarMutation(async (api, body: CalendarSettings) =>
    unwrap(await api.PUT("/api/calendar/settings", { body })),
  );
}

/** The meeting providers that are on, and whether I can use each. */
export function useMeetingOptions() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "meetings"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/calendar/meetings")),
  });
}

export function useCreateMeeting() {
  const api = useApi();
  return useMutation({
    mutationFn: async (body: Schemas["NewMeeting"]) =>
      unwrap(await api.POST("/api/calendar/meetings", { body })),
  });
}

/** A simple email check before sending a guest to the server. */
export function looksLikeEmail(s: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(s.trim());
}

// ---------------------------------------------------------------- reminders

/** Reminder presets, in minutes before the event starts. */
export const REMINDER_PRESETS = [0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10080] as const;
/** The server keeps at most this many reminders per event, up to four weeks ahead. */
export const MAX_REMINDERS = 5;
export const MAX_REMINDER_MINUTES = 40320;

export type ReminderUnit = "minutes" | "hours" | "days" | "weeks";
export const REMINDER_UNITS: Record<ReminderUnit, number> = {
  minutes: 1,
  hours: 60,
  days: 1440,
  weeks: 10080,
};

/** A reminder as a count and the largest unit that divides it; 0 is "at start". */
export function reminderParts(minutes: number): { count: number; unit: ReminderUnit } {
  for (const unit of ["weeks", "days", "hours"] as const) {
    const size = REMINDER_UNITS[unit];
    if (minutes > 0 && minutes % size === 0) return { count: minutes / size, unit };
  }
  return { count: minutes, unit: "minutes" };
}

/** Sorted, without duplicates, capped like the server does. */
export function normalizeReminders(list: number[]): number[] {
  return [...new Set(list)]
    .filter((m) => Number.isInteger(m) && m >= 0 && m <= MAX_REMINDER_MINUTES)
    .sort((a, b) => a - b)
    .slice(0, MAX_REMINDERS);
}
