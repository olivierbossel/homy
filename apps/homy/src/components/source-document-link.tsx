import { type EntryTarget, useEntrySource } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { FileText } from "lucide-react";
import { useTranslation } from "react-i18next";

/**
 * The document an entry (a bill, a transaction, a subscription, an event) was made from, as a
 * link that opens it in Documents. Shows nothing when there is none the member can see, or when
 * Documents is off.
 */
export function SourceDocumentLink({ target, id }: { target: EntryTarget; id: string }) {
  const { t } = useTranslation();
  const doc = useEntrySource(target, id).data;
  if (!doc) return null;
  return (
    <Link
      to="/documents"
      search={{ open: doc.id }}
      className="inline-flex max-w-full items-center gap-2 justify-self-start rounded-full bg-secondary px-3.5 py-2 text-sm hover:bg-accent"
    >
      <FileText className="size-4 shrink-0 text-muted-foreground" />
      <span className="text-muted-foreground">{t("docs.entries.source")}</span>
      <span className="truncate font-medium">{doc.title}</span>
    </Link>
  );
}
