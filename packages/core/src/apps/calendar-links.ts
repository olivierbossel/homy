import type { Schemas } from "@homy/api-client";
import { unwrap } from "@homy/api-client";
import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { localTimeZone } from "../format";
import { useShareBase, visit } from "../hooks/file-shares";
import { useApi, useSession } from "../provider";
import { calendarKeys, type Occurrence } from "./calendar";
import { useAppEnabled } from "./index";

export type CalendarShareLink = Schemas["CalendarShareLink"];
export type NewCalendarShare = Schemas["NewCalendarShare"];
export type UpdateCalendarShare = Schemas["UpdateCalendarShare"];
export type SharedCalendarsInfo = Schemas["SharedCalendarsInfo"];
export type SharedEvent = Schemas["SharedEvent"];
export type SharedEventInput = Schemas["SharedEventInput"];

/** The member's links to calendars (a manager's: the whole household's with `all`). */
export function useCalendarShares(all = false, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("calendar");
  return useQuery({
    queryKey: [...calendarKeys.all(hid), "shares", all],
    enabled: on && enabled,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/calendar-shares", { params: { query: { all: all || undefined } } }),
      ),
  });
}

/** Make, change, stop, delete and (guardians) approve links to calendars. */
export function useCalendarShareOps() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const refresh = () =>
    void qc.invalidateQueries({ queryKey: [...calendarKeys.all(hid), "shares"] });
  return {
    create: async (body: NewCalendarShare) => {
      const link = unwrap(await api.POST("/api/calendar-shares", { body }));
      refresh();
      return link;
    },
    /** Its address stays the same; what is left out of `change` stays as it is. */
    update: async (id: string, change: UpdateCalendarShare) => {
      const link = unwrap(
        await api.PATCH("/api/calendar-shares/{id}", { params: { path: { id } }, body: change }),
      );
      refresh();
      return link;
    },
    /** Delete a link that doesn't work any more. */
    forget: async (id: string) => {
      unwrap(
        await api.DELETE("/api/calendar-shares/{id}", {
          params: { path: { id }, query: { forever: true } },
        }),
      );
      refresh();
    },
    revoke: async (id: string) => {
      unwrap(await api.DELETE("/api/calendar-shares/{id}", { params: { path: { id } } }));
      refresh();
    },
    decide: async (id: string, approve: boolean) => {
      unwrap(
        await api.POST("/api/calendar-shares/{id}/decision", {
          params: { path: { id } },
          body: { approve },
        }),
      );
      refresh();
    },
  };
}

/** The address a link opens at: the public address when remote access has one, else `origin`. */
export function calendarShareUrl(
  link: Pick<CalendarShareLink, "url" | "token">,
  origin: string,
): string {
  return link.url ?? `${origin.replace(/\/$/, "")}/k/${link.token}`;
}

// ------------------------------------------------------------ the visitor's side

/** URLs of the API behind a link, for a visitor (no account; `grant` after the password). */
export function sharedCalendarsUrl(
  base: string,
  token: string,
  what: "" | "unlock" | "events" | "calendar.ics" | `events/${string}` = "",
  query: { grant?: string | null; from?: string; to?: string; tz?: string } = {},
): string {
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(query)) if (v) q.set(k, v);
  const qs = q.toString();
  return `${base.replace(/\/$/, "")}/api/k/${encodeURIComponent(token)}${what ? `/${what}` : ""}${qs ? `?${qs}` : ""}`;
}

/** What a link to calendars shows. */
export function useSharedCalendarsInfo(token: string, grant: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared-calendars", token, grant],
    queryFn: () => visit<SharedCalendarsInfo>(sharedCalendarsUrl(base, token, "", { grant })),
    retry: false,
  });
}

/** The events of a link between two days (inclusive), in the visitor's time zone. */
export function useSharedRange(token: string, grant: string | null, from: string, to: string) {
  const base = useShareBase();
  const tz = localTimeZone();
  return useQuery({
    queryKey: ["shared-calendars", token, grant, "range", from, to, tz],
    queryFn: () =>
      visit<Occurrence[]>(sharedCalendarsUrl(base, token, "events", { grant, from, to, tz })),
    placeholderData: keepPreviousData,
    retry: false,
  });
}

/** An event of a link, with its notes when the link includes them. */
export function useSharedEvent(token: string, grant: string | null, id: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared-calendars", token, grant, "event", id],
    enabled: !!id,
    queryFn: () => visit<SharedEvent>(sharedCalendarsUrl(base, token, `events/${id}`, { grant })),
    retry: false,
  });
}

/** Give a link's password; resolves to the grant. */
export function useSharedCalendarsUnlock(token: string) {
  const base = useShareBase();
  return async (password: string) =>
    (
      await visit<{ grant: string }>(sharedCalendarsUrl(base, token, "unlock"), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ password }),
      })
    ).grant;
}

/** Add, change, skip and delete the events of a link that allows it. */
export function useSharedEventOps(token: string, grant: string | null) {
  const base = useShareBase();
  const qc = useQueryClient();
  const call = async <T>(method: string, what: "events" | `events/${string}`, body?: object) => {
    try {
      return await visit<T>(sharedCalendarsUrl(base, token, what, { grant }), {
        method,
        ...(body && {
          headers: { "content-type": "application/json" },
          body: JSON.stringify(body),
        }),
      });
    } finally {
      // Also after a refusal: the link may have changed since it was opened.
      await qc.invalidateQueries({ queryKey: ["shared-calendars", token] });
    }
  };
  return {
    add: (body: SharedEventInput) => call<SharedEvent>("POST", "events", body),
    change: (id: string, body: SharedEventInput) =>
      call<SharedEvent>("PATCH", `events/${id}`, body),
    remove: (id: string) => call<null>("DELETE", `events/${id}`),
    skip: (id: string, startsAt: string) =>
      call<SharedEvent>("POST", `events/${id}/skip`, { starts_at: startsAt }),
  };
}
