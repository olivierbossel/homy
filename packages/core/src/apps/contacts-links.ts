import type { Schemas } from "@homy/api-client";
import { unwrap } from "@homy/api-client";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useShareBase, visit } from "../hooks/file-shares";
import { useApi, useSession } from "../provider";
import { contactKeys } from "./contacts";
import { useAppEnabled } from "./index";

export type ContactShareLink = Schemas["ContactShareLink"];
export type NewContactShare = Schemas["NewContactShare"];
export type SharedContactsInfo = Schemas["SharedContactsInfo"];
export type SharedContact = Schemas["SharedContact"];

/** The member's links to address books (a manager's: the whole household's with `all`). */
export function useContactShares(all = false, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("contacts");
  return useQuery({
    queryKey: [...contactKeys.all(hid), "shares", all],
    enabled: on && enabled,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/contact-shares", { params: { query: { all: all || undefined } } }),
      ),
  });
}

/** Make, stop and (guardians) approve links to address books. */
export function useContactShareOps() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const refresh = () =>
    void qc.invalidateQueries({ queryKey: [...contactKeys.all(hid), "shares"] });
  return {
    create: async (body: NewContactShare) => {
      const link = unwrap(await api.POST("/api/contact-shares", { body }));
      refresh();
      return link;
    },
    revoke: async (id: string) => {
      unwrap(await api.DELETE("/api/contact-shares/{id}", { params: { path: { id } } }));
      refresh();
    },
    decide: async (id: string, approve: boolean) => {
      unwrap(
        await api.POST("/api/contact-shares/{id}/decision", {
          params: { path: { id } },
          body: { approve },
        }),
      );
      refresh();
    },
  };
}

/** The address a link opens at: the public address when remote access has one, else `origin`. */
export function contactShareUrl(
  link: Pick<ContactShareLink, "url" | "token">,
  origin: string,
): string {
  return link.url ?? `${origin.replace(/\/$/, "")}/c/${link.token}`;
}

// ------------------------------------------------------------ the visitor's side

/** URLs of the API behind a link, for a visitor (no account; `grant` after the password). */
export function sharedContactsUrl(
  base: string,
  token: string,
  what: "" | "unlock" | "contacts" | "contacts.vcf" | `contacts/${string}/photo` = "",
  query: { grant?: string | null; contact?: string; book?: string; v?: string } = {},
): string {
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(query)) if (v) q.set(k, v);
  const qs = q.toString();
  return `${base.replace(/\/$/, "")}/api/c/${encodeURIComponent(token)}${what ? `/${what}` : ""}${qs ? `?${qs}` : ""}`;
}

/** What a link to address books shows. */
export function useSharedContactsInfo(token: string, grant: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared-contacts", token, grant],
    queryFn: () => visit<SharedContactsInfo>(sharedContactsUrl(base, token, "", { grant })),
    retry: false,
  });
}

/** The contacts of a link, by name. */
export function useSharedContacts(token: string, grant: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared-contacts", token, grant, "list"],
    queryFn: () => visit<SharedContact[]>(sharedContactsUrl(base, token, "contacts", { grant })),
    retry: false,
  });
}

/** Give a link's password; resolves to the grant. */
export function useSharedContactsUnlock(token: string) {
  const base = useShareBase();
  return async (password: string) =>
    (
      await visit<{ grant: string }>(sharedContactsUrl(base, token, "unlock"), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ password }),
      })
    ).grant;
}

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** The contacts a visitor looks for: by name, organisation, nickname, job, email or phone. */
export function findSharedContacts(list: SharedContact[], q: string, book: string | null) {
  const term = fold(q.trim());
  const digits = term.replace(/[\s().-]/g, "");
  return list.filter((c) => {
    if (book && c.address_book_id !== book) return false;
    if (!term) return true;
    const text = fold(
      [c.name, c.nickname, c.organization, c.job_title, ...c.emails.map((e) => e.value)].join("\n"),
    );
    return (
      text.includes(term) ||
      (/^\+?\d+$/.test(digits) &&
        c.phones.some((p) => p.value.replace(/[\s().-]/g, "").includes(digits)))
    );
  });
}
