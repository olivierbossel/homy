import { contactShareUrl, useAddressBooks, useContactShareOps, useContactShares } from "@homy/core";
import { useTranslation } from "react-i18next";
import { type LinkKind, LinksSection, ShareListsDialog } from "@/components/list-links";

function useKind(): LinkKind {
  const { revoke, decide } = useContactShareOps();
  return {
    words: "contacts.links",
    testId: "contact-links",
    urlOf: contactShareUrl,
    revoke,
    decide,
  };
}

/** Share address books by one link. */
export function ShareBooksDialog({
  initial,
  onClose,
}: {
  /** The books picked first; closed when null. */
  initial: string[] | null;
  onClose: () => void;
}) {
  const ops = useContactShareOps();
  return (
    <ShareListsDialog
      kind={useKind()}
      initial={initial}
      onClose={onClose}
      items={useAddressBooks().data ?? []}
      extra={(b) => <span className="text-xs text-muted-foreground tabular-nums">{b.count}</span>}
      links={useContactShares(false, !!initial).data ?? []}
      create={(address_book_ids, options) => ops.create({ address_book_ids, ...options })}
    />
  );
}

/** In Settings → Shared links: the links to address books, when there are any. */
export function ContactLinksSettings({ everyone }: { everyone: boolean }) {
  const { t } = useTranslation();
  const links = useContactShares(everyone).data ?? [];
  return <LinksSection kind={useKind()} title={t("contacts.books.title")} links={links} />;
}
