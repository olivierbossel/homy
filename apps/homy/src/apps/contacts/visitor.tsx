import {
  ApiError,
  findSharedContacts,
  indexLetter,
  type SharedContact,
  type SharedContactsInfo,
  sharedContactsUrl,
  useShareBase,
  useSharedContacts,
  useSharedContactsInfo,
  useSharedContactsUnlock,
} from "@homy/core";
import { useParams } from "@tanstack/react-router";
import { Download, Link2Off, Lock, Search } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { Logo } from "@/components/logo";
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
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";
import { Avatar } from "./avatar";
import { ContactDetails, contactSubtitle } from "./card";

/**
 * What a link to address books shows to anyone holding it, without an account: its contacts, to
 * search, read and (when the link allows it) save. A link with a password asks for it first.
 */
export function SharedContactsPage() {
  const { t } = useTranslation();
  const { token } = useParams({ strict: false }) as { token: string };
  const key = `homy.contacts.${token}`;
  const [grant, setGrant] = useState<string | null>(() => sessionStorage.getItem(key));
  const info = useSharedContactsInfo(token, grant);

  if (info.isPending) {
    return (
      <div className="grid min-h-dvh place-items-center p-4">
        <Skeleton className="h-64 w-full max-w-md rounded-3xl" />
      </div>
    );
  }
  if (info.isError || !info.data) {
    return (
      <AuthLayout title={t("share.goneTitle")} hint={t("share.gone")}>
        <div className="tile size-12" style={tileStyle("contacts")}>
          <Link2Off className="size-6" />
        </div>
      </AuthLayout>
    );
  }
  if (info.data.locked) {
    return (
      <Unlock
        token={token}
        onGrant={(g) => {
          sessionStorage.setItem(key, g);
          setGrant(g);
        }}
      />
    );
  }
  return <SharedList token={token} grant={grant} info={info.data} />;
}

function Unlock({ token, onGrant }: { token: string; onGrant: (grant: string) => void }) {
  const { t } = useTranslation();
  const unlock = useSharedContactsUnlock(token);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  return (
    <AuthLayout title={t("contacts.links.protected")} hint={t("share.locked")}>
      <form
        className="grid gap-4"
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          setError(undefined);
          try {
            onGrant(await unlock(password));
          } catch (err) {
            setError(
              err instanceof ApiError && err.status === 401
                ? t("share.wrongPassword")
                : t("errors.generic"),
            );
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="grid gap-2">
          <Label htmlFor="contacts-pw">{t("share.password")}</Label>
          <Input
            id="contacts-pw"
            type="password"
            autoFocus
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <FieldError message={error} />
        <Button type="submit" className="h-11 rounded-full" disabled={busy || !password}>
          <Lock />
          {t("share.open")}
        </Button>
      </form>
    </AuthLayout>
  );
}

function SharedList({
  token,
  grant,
  info,
}: {
  token: string;
  grant: string | null;
  info: SharedContactsInfo;
}) {
  const { t, i18n } = useTranslation();
  const base = useShareBase();
  const list = useSharedContacts(token, grant);
  const [q, setQ] = useState("");
  const [book, setBook] = useState<string | null>(null);
  const [open, setOpen] = useState<SharedContact | null>(null);
  const found = useMemo(() => findSharedContacts(list.data ?? [], q, book), [list.data, q, book]);
  const letters = useMemo(() => {
    const map = new Map<string, SharedContact[]>();
    for (const c of found) {
      const l = indexLetter(c.name);
      map.set(l, [...(map.get(l) ?? []), c]);
    }
    return [...map.entries()];
  }, [found]);
  const photo = (c: SharedContact) =>
    c.photo_etag
      ? sharedContactsUrl(base, token, `contacts/${c.id}/photo`, { grant, v: c.photo_etag })
      : undefined;
  const title = info.books.map((b) => b.name).join(", ");

  return (
    <div className="mx-auto grid min-h-dvh max-w-3xl content-start gap-6 p-4 sm:p-8">
      <header className="flex flex-wrap items-center justify-between gap-4">
        <Logo />
        <p className="text-sm text-muted-foreground">{t("share.sharedWithYou")}</p>
      </header>
      <main className="panel grid gap-4 p-(--panel-pad)">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="min-w-0">
            <h1 className="text-2xl font-light tracking-tight break-words">{title}</h1>
            {list.data && (
              <p className="text-sm text-muted-foreground tabular-nums">
                {t("contacts.links.count", { count: found.length })}
              </p>
            )}
          </div>
          {info.allow_download && !!list.data?.length && (
            <Button asChild>
              <a
                href={sharedContactsUrl(base, token, "contacts.vcf", {
                  grant,
                  book: book ?? undefined,
                })}
                title={t("contacts.links.saveHint")}
              >
                <Download />
                {t("contacts.links.saveAll")}
              </a>
            </Button>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative min-w-0 flex-1 basis-56">
            <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              type="search"
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder={t("contacts.links.search")}
              aria-label={t("contacts.links.search")}
              className="h-11 rounded-full pl-10"
            />
          </div>
          {info.books.length > 1 && (
            <Select value={book ?? "_all"} onValueChange={(v) => setBook(v === "_all" ? null : v)}>
              <SelectTrigger
                className="h-11 w-auto rounded-full"
                aria-label={t("contacts.books.book")}
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="_all">{t("contacts.links.allBooks")}</SelectItem>
                {info.books.map((b) => (
                  <SelectItem key={b.id} value={b.id}>
                    {b.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
        </div>
        {list.isPending ? (
          <Skeleton className="h-40 rounded-2xl" />
        ) : list.isError ? (
          <p className="p-6 text-center text-sm text-muted-foreground">{t("errors.generic")}</p>
        ) : found.length === 0 ? (
          <p className="p-6 text-center text-sm text-muted-foreground">
            {q.trim() ? t("contacts.links.noMatch", { q: q.trim() }) : t("contacts.links.empty")}
          </p>
        ) : (
          <div className="grid gap-2" data-testid="shared-contacts">
            {letters.map(([letter, cs]) => (
              <section key={letter}>
                <h2 className="px-3 pt-2 pb-1 text-xs font-medium text-muted-foreground">
                  {letter}
                </h2>
                <ul className="grid">
                  {cs.map((c) => (
                    <li key={c.id}>
                      <button
                        type="button"
                        onClick={() => setOpen(c)}
                        className="flex w-full min-w-0 items-center gap-3 rounded-row px-3 py-2.5 text-left transition hover:bg-accent"
                      >
                        <Avatar c={{ name: c.name, kind: c.kind }} preview={photo(c)} />
                        <span className="grid min-w-0 flex-1">
                          <span className="truncate font-medium">{c.name}</span>
                          <span className="truncate text-sm text-muted-foreground">
                            {[c.job_title, c.organization].filter(Boolean).join(" · ") ||
                              c.phones[0]?.value ||
                              c.emails[0]?.value}
                          </span>
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            ))}
          </div>
        )}
      </main>
      {info.expires_at && (
        <p className="text-center text-xs text-muted-foreground">
          {t("share.expires", {
            date: new Date(info.expires_at).toLocaleDateString(i18n.language),
          })}
        </p>
      )}
      <Dialog open={!!open} onOpenChange={(o) => !o && setOpen(null)}>
        {open && (
          <DialogContent size="lg">
            <DialogHeader>
              <div className="flex items-center gap-4 pr-8">
                <Avatar c={{ name: open.name, kind: open.kind }} size="lg" preview={photo(open)} />
                <div className="grid min-w-0">
                  <DialogTitle className="text-xl font-medium">{open.name}</DialogTitle>
                  <DialogDescription>
                    {contactSubtitle(open) ||
                      (open.kind === "organization"
                        ? t("contacts.organization")
                        : t("contacts.person"))}
                  </DialogDescription>
                </div>
              </div>
            </DialogHeader>
            <DialogBody>
              <ContactDetails c={open} />
            </DialogBody>
            {info.allow_download && (
              <DialogFooter>
                <Button asChild>
                  <a
                    href={sharedContactsUrl(base, token, "contacts.vcf", {
                      grant,
                      contact: open.id,
                    })}
                  >
                    <Download />
                    {t("contacts.links.save")}
                  </a>
                </Button>
              </DialogFooter>
            )}
          </DialogContent>
        )}
      </Dialog>
    </div>
  );
}
