import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { localTimeZone } from "../format";
import { useCurrentHousehold } from "../hooks/households";
import { useApi, useSession } from "../provider";
import type { SpaceFilter } from "../spaces";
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

/** Calendar colors (as the server stores them) and their hues; the app draws them with the
 * per-theme `--cal-*` lightness and chroma tokens. */
export const CALENDAR_COLORS = {
  violet: 295,
  blue: 250,
  teal: 195,
  green: 150,
  amber: 80,
  orange: 50,
  red: 25,
  pink: 350,
} as const;
export type CalendarColor = keyof typeof CALENDAR_COLORS;

export function calendarHue(color: string | null | undefined): number {
  return CALENDAR_COLORS[(color ?? "violet") as CalendarColor] ?? CALENDAR_COLORS.violet;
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

/** Calendar items between two days (inclusive, `YYYY-MM-DD`) in the device's time zone. */
export function useCalendar(from: string, to: string, space: SpaceFilter = "all") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const tz = localTimeZone();
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "range", from, to, tz, space],
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/events", { params: { query: { from, to, tz, space } } })),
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
    onSuccess: () => qc.invalidateQueries({ queryKey: calendarKeys.all(hid) }),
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
