import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useCurrentHousehold } from "../hooks/households";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type Contact = Schemas["Contact"];
export type NewContact = Schemas["NewContact"];
export type UpdateContact = Schemas["UpdateContact"];
export type ContactActivity = Schemas["ContactActivity"];
export type AddressBook = Schemas["AddressBook"];
export type NewAddressBook = Schemas["NewAddressBook"];
export type UpdateAddressBook = Schemas["UpdateAddressBook"];
export type Labeled = Schemas["Labeled"];
export type PostalAddress = Schemas["PostalAddress"];
export type ContactProfile = Schemas["ContactProfile"];
export type Related = Schemas["Related"];
export type ContactDate = Schemas["ContactDate"];
export type ContactDuplicates = Schemas["ContactDuplicates"];

/** Year Homy (and Apple) use for dates without a year. */
export const NO_BIRTH_YEAR = 1604;

/** Labels offered for each list; members may also type their own. */
export const CONTACT_LABELS = {
  phones: ["mobile", "iphone", "home", "work", "main", "home fax", "work fax", "pager", "other"],
  emails: ["home", "work", "other"],
  addresses: ["home", "work", "other"],
  urls: ["homepage", "home", "work", "other"],
  related: [
    "spouse",
    "partner",
    "child",
    "mother",
    "father",
    "parent",
    "brother",
    "sister",
    "friend",
    "assistant",
    "manager",
    "other",
  ],
  dates: ["anniversary", "other"],
} as const;

/** Messaging and social services offered; any other name works too. */
export const PROFILE_SERVICES = [
  "signal",
  "whatsapp",
  "telegram",
  "threema",
  "skype",
  "xmpp",
  "x",
  "linkedin",
  "instagram",
  "facebook",
  "mastodon",
  "bluesky",
  "github",
  "other",
] as const;

const ALL_LABELS = new Set<string>(Object.values(CONTACT_LABELS).flat());

/** The i18n key of a well-known label (`contacts.labels.<key>`), or null for one a member typed. */
export function labelKey(label: string): string | null {
  if (!ALL_LABELS.has(label)) return null;
  return label.replace(/ (\w)/g, (_, c: string) => c.toUpperCase());
}

/** A profile's address on the web, when its service has one. */
export function profileUrl(p: ContactProfile): string | null {
  const v = p.value.trim().replace(/^@/, "");
  if (/^https?:\/\//.test(v)) return v;
  const base: Record<string, string> = {
    x: "https://x.com/",
    linkedin: "https://www.linkedin.com/in/",
    instagram: "https://instagram.com/",
    facebook: "https://facebook.com/",
    github: "https://github.com/",
    bluesky: "https://bsky.app/profile/",
    telegram: "https://t.me/",
  };
  const b = base[p.service];
  return b ? b + v : null;
}

/** An address on as many lines as it has parts. */
export function addressLines(a: PostalAddress): string[] {
  const city = [a.postal_code, a.locality].filter((s) => s?.trim()).join(" ");
  return [a.street, city, a.region, a.country]
    .flatMap((s) => (s ?? "").split("\n"))
    .map((s) => s.trim())
    .filter(Boolean);
}

/** Up to two initials for an avatar. */
export function initials(name: string): string {
  const words = name
    .replace(/^(dr|dre|prof|me|mme|m)\.?\s+/i, "")
    .split(/\s+/)
    .filter((w) => /\p{L}/u.test(w));
  const first = words[0]?.[0] ?? name[0] ?? "?";
  const last = words.length > 1 ? (words[words.length - 1]?.[0] ?? "") : "";
  return (first + last).toUpperCase();
}

/** Letter a contact is filed under (accents folded, `#` for anything else). */
export function indexLetter(name: string): string {
  const c = name
    .replace(/^(dr|dre|prof|me|mme)\.?\s+/i, "")
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .charAt(0)
    .toUpperCase();
  return /[A-Z]/.test(c) ? c : "#";
}

export const contactKeys = {
  all: (hid: string | null) => ["contacts", hid] as const,
};

// ---------------------------------------------------------------- address books

/** The address books I can see: the Family's, then my own. */
export function useAddressBooks() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("contacts");
  return useQuery({
    queryKey: [...contactKeys.all(hid), "books"],
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/contact-books")),
  });
}

/** Whether I may create and change Family address books: the owner and admins. */
export function useCanManageFamilyBooks(): boolean {
  const role = useCurrentHousehold()?.role;
  return role === "owner" || role === "admin";
}

function useContactMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: contactKeys.all(hid) });
      // Birthdays show on the calendar.
      qc.invalidateQueries({ queryKey: ["calendar", hid] });
    },
  });
}

export function useCreateAddressBook() {
  return useContactMutation(async (api, body: NewAddressBook) =>
    unwrap(await api.POST("/api/contact-books", { body })),
  );
}

export function useUpdateAddressBook() {
  return useContactMutation(async (api, { id, ...body }: UpdateAddressBook & { id: string }) =>
    unwrap(await api.PATCH("/api/contact-books/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteAddressBook() {
  return useContactMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/contact-books/{id}", { params: { path: { id } } })),
  );
}

// ---------------------------------------------------------------- contacts

export type ContactFilter = {
  q?: string;
  favorite?: boolean;
  /** One book, even a hidden one; otherwise every book I see and don't hide. */
  bookId?: string | null;
  group?: string | null;
};

export function useContacts(filter: ContactFilter = {}, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const q = filter.q?.trim();
  const query = {
    ...(q ? { q } : {}),
    ...(filter.favorite ? { favorite: true } : {}),
    ...(filter.bookId ? { address_book_id: filter.bookId } : {}),
    ...(filter.group ? { group: filter.group } : {}),
  };
  return useQuery({
    queryKey: [...contactKeys.all(hid), "list", query],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/contacts", { params: { query } })),
    placeholderData: keepPreviousData,
  });
}

export function useContact(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...contactKeys.all(hid), "one", id],
    queryFn: async () =>
      unwrap(await api.GET("/api/contacts/{id}", { params: { path: { id: id ?? "" } } })),
    enabled: !!id,
  });
}

export function useContactActivity(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const today = isoDay();
  return useQuery({
    queryKey: [...contactKeys.all(hid), "activity", id, today],
    queryFn: async () =>
      unwrap(
        await api.GET("/api/contacts/{id}/activity", {
          params: { path: { id: id ?? "" }, query: { today } },
        }),
      ),
    enabled: !!id,
  });
}

export function useCreateContact() {
  return useContactMutation(async (api, body: NewContact) =>
    unwrap(await api.POST("/api/contacts", { body })),
  );
}

export function useUpdateContact() {
  return useContactMutation(async (api, { id, ...body }: UpdateContact & { id: string }) =>
    unwrap(await api.PATCH("/api/contacts/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteContact() {
  return useContactMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/contacts/{id}", { params: { path: { id } } })),
  );
}

export function useCopyContact() {
  return useContactMutation(async (api, { id, bookId }: { id: string; bookId: string }) =>
    unwrap(
      await api.POST("/api/contacts/{id}/copy", {
        params: { path: { id } },
        body: { address_book_id: bookId },
      }),
    ),
  );
}

export function useMoveContact() {
  return useContactMutation(async (api, { id, bookId }: { id: string; bookId: string }) =>
    unwrap(
      await api.POST("/api/contacts/{id}/move", {
        params: { path: { id } },
        body: { address_book_id: bookId },
      }),
    ),
  );
}

/** Contacts that look like the same person, in the books I can change. */
export function useDuplicates(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...contactKeys.all(hid), "duplicates"],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/contacts/duplicates")),
  });
}

export function useMergeContacts() {
  return useContactMutation(async (api, body: { keep: string; merge: string[] }) =>
    unwrap(await api.POST("/api/contacts/merge", { body })),
  );
}

// ---------------------------------------------------------------- photos

/** A contact's photo as a blob; `etag` (the contact's `photo_etag`) refreshes it. */
export function useContactPhoto(id: string | null, etag: string | null | undefined) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...contactKeys.all(hid), "photo", id, etag],
    enabled: !!id && !!etag,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () => {
      const r = await api.GET("/api/contacts/{id}/photo", {
        params: { path: { id: id ?? "" } },
        parseAs: "blob",
      });
      return unwrap(r) as unknown as Blob;
    },
  });
}

/** The photo of a member: the one of a contact card that is theirs. Nothing while Contacts is off. */
export function useMemberPhoto(userId: string) {
  const cards = useContacts({}, useAppEnabled("contacts")).data;
  const card = cards?.find((c) => c.user_id === userId && c.photo_etag);
  return useContactPhoto(card?.id ?? null, card?.photo_etag);
}

export function useSetContactPhoto() {
  return useContactMutation(async (api, { id, file }: { id: string; file: Blob }) => {
    const form = new FormData();
    form.append("file", file, "photo");
    return unwrap(
      await api.PUT("/api/contacts/{id}/photo", {
        params: { path: { id } },
        // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
        body: form as any,
        bodySerializer: (b) => b as unknown as FormData,
      }),
    );
  });
}

export function useDeleteContactPhoto() {
  return useContactMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/contacts/{id}/photo", { params: { path: { id } } })),
  );
}

// ---------------------------------------------------------------- vCard

export function useImportVcard() {
  return useContactMutation(
    async (api, { file, filename, bookId }: { file: Blob; filename: string; bookId?: string }) => {
      const form = new FormData();
      form.append("file", file, filename);
      return unwrap(
        await api.POST("/api/contacts/import", {
          params: { query: bookId ? { address_book_id: bookId } : {} },
          // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
          body: form as any,
          bodySerializer: (b) => b as unknown as FormData,
        }),
      );
    },
  );
}

/** Fetch one book (or every book I see) as vCard text. */
export function useExportVcard() {
  const api = useApi();
  return useMutation({
    mutationFn: async (bookId?: string) => {
      const { data, response } = await api.GET("/api/contacts/export.vcf", {
        params: { query: bookId ? { address_book_id: bookId } : {} },
        parseAs: "text",
      });
      if (!response.ok || typeof data !== "string") throw new Error(`HTTP ${response.status}`);
      return data;
    },
  });
}

/** Fetch one contact as vCard text, photo included. */
export function useContactVcard() {
  const api = useApi();
  return useMutation({
    mutationFn: async (id: string) => {
      const { data, response } = await api.GET("/api/contacts/{id}/vcard", {
        params: { path: { id } },
        parseAs: "text",
      });
      if (!response.ok || typeof data !== "string") throw new Error(`HTTP ${response.status}`);
      return data;
    },
  });
}

/** A vCard without its photo, small enough for a QR code. */
export function vcardWithoutPhoto(vcf: string): string {
  const out: string[] = [];
  let skipping = false;
  for (const line of vcf.split(/\r?\n/)) {
    if (skipping && /^[ \t]/.test(line)) continue;
    skipping = /^PHOTO[;:]/i.test(line);
    if (!skipping && line) out.push(line);
  }
  return `${out.join("\r\n")}\r\n`;
}
