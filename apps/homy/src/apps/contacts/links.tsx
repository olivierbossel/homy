import { contactShareUrl, useAddressBooks, useContactShareOps, useContactShares } from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { Contact } from "lucide-react";
import { useTranslation } from "react-i18next";
import { EmailPanel } from "@/components/share/email";
import {
  EditListLink,
  type ListKind,
  type ListLink,
  ListPeople,
  ListsPanel,
  useListLinks,
} from "@/components/share/lists";
import { useShareBook } from "@/components/share/ways";

function useKind(): ListKind {
  const { update, revoke, forget, decide } = useContactShareOps();
  return {
    id: "contacts",
    words: "contacts.links",
    testId: "contact-links",
    urlOf: contactShareUrl,
    idsOf: (l) => ("address_book_ids" in l ? (l.address_book_ids as string[]) : []),
    update: (id, address_book_ids, options) => update(id, { address_book_ids, ...options }),
    revoke,
    forget,
    decide,
  };
}

/** In the Share window: who sees one of them, in Homy. */
export function ShareBooksPeople({ first, onClose }: { first?: string; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <ListPeople
      label={t("contacts.books.book")}
      first={first}
      items={useAddressBooks().data ?? []}
      shareable={useShareBook()}
      onClose={onClose}
    />
  );
}

/** In the Share window: address books by one link. */
export function ShareBooksPanel({
  initial,
  onEmail,
}: {
  /** Those picked first. */
  initial: string[];
  onEmail?: (id: string) => void;
}) {
  const ops = useContactShareOps();
  return (
    <ListsPanel
      kind={useKind()}
      initial={initial}
      items={useAddressBooks().data ?? []}
      extra={(b) => <span className="text-xs text-muted-foreground tabular-nums">{b.count}</span>}
      links={useContactShares().data ?? []}
      create={(address_book_ids, options) => ops.create({ address_book_ids, ...options })}
      onEmail={onEmail}
    />
  );
}

/** In the Share window: a link to address books by email. */
export function ShareBooksEmail({
  ids,
  first,
  onSent,
}: {
  /** What a new link shows; without any, only the links there are can be sent. */
  ids: string[];
  first?: string;
  onSent: () => void;
}) {
  const ops = useContactShareOps();
  const links = useContactShares();
  if (!links.data) return null;
  return (
    <EmailPanel
      kind="contacts"
      links={links.data.filter(
        (l) =>
          l.id === first || ids.length === 0 || ids.some((id) => l.address_book_ids.includes(id)),
      )}
      first={first}
      create={ids.length > 0 ? () => ops.create({ address_book_ids: ids }) : undefined}
      onSent={onSent}
    />
  );
}

function EditBookLink({ link, onDone }: { link: ListLink; onDone: () => void }) {
  return (
    <EditListLink
      kind={useKind()}
      items={useAddressBooks().data ?? []}
      extra={(b) => <span className="text-xs text-muted-foreground tabular-nums">{b.count}</span>}
      link={link}
      onDone={onDone}
    />
  );
}

/** The member's links to address books, on the page of everything they share. */
export function useBookLinks(everyone: boolean) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  return useListLinks(
    useKind(),
    "address_book",
    useContactShares(everyone),
    (link, done) => <EditBookLink link={link} onDone={done} />,
    {
      label: t("shares.showInContacts"),
      icon: Contact,
      onSelect: () => void navigate({ to: "/contacts" }),
    },
  );
}
