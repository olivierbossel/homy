import {
  type Contact,
  type ContactDuplicates,
  useAddressBooks,
  useDuplicates,
  useMergeContacts,
} from "@homy/core";
import { Check, Loader2, Merge } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { Avatar } from "./avatar";

/** Likely duplicates, each group merged into the contact the member keeps. */
export function DuplicatesDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const dups = useDuplicates(open);
  const groups = dups.data ?? [];
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="3xl">
        <DialogHeader>
          <DialogTitle>{t("contacts.merge.title")}</DialogTitle>
          <DialogDescription>{t("contacts.merge.hint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {dups.isLoading ? (
            <Skeleton className="h-40 rounded-2xl" />
          ) : groups.length === 0 ? (
            <p className="py-6 text-center text-sm text-muted-foreground">
              {t("contacts.merge.none")}
            </p>
          ) : (
            <div className="grid gap-4">
              {groups.map((g) => (
                <MergeGroup key={g.contacts.map((c) => c.id).join()} group={g} />
              ))}
            </div>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}

/** The fields the merge compares, side by side. */
function summary(c: Contact): string[] {
  return [
    c.organization,
    c.job_title,
    ...c.phones.map((p) => p.value),
    ...c.emails.map((e) => e.value),
    c.birthday ?? "",
  ].filter(Boolean);
}

export function MergeGroup({
  group,
  onMerged,
}: {
  group: ContactDuplicates;
  onMerged?: () => void;
}) {
  const { t } = useTranslation();
  const merge = useMergeContacts();
  const books = useAddressBooks().data ?? [];
  // Keep the fullest contact by default.
  const [keep, setKeep] = useState(
    () => [...group.contacts].sort((a, b) => summary(b).length - summary(a).length)[0]?.id ?? "",
  );
  const book = books.find((b) => b.id === group.contacts[0]?.address_book_id);
  return (
    <section
      className="grid gap-3 rounded-2xl bg-secondary/50 p-3"
      aria-label={group.contacts[0]?.name}
    >
      {book && <p className="px-1 text-xs text-muted-foreground">{book.name}</p>}
      <fieldset className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
        <legend className="sr-only">{t("contacts.merge.keep")}</legend>
        {group.contacts.map((c) => (
          <label
            key={c.id}
            className={cn(
              "flex cursor-pointer gap-3 rounded-2xl border bg-card p-3 transition",
              keep === c.id ? "border-primary ring-1 ring-primary" : "border-transparent",
            )}
          >
            <input
              type="radio"
              name={`keep-${group.contacts[0]?.id}`}
              className="sr-only"
              checked={keep === c.id}
              onChange={() => setKeep(c.id)}
            />
            <Avatar c={c} />
            <span className="grid min-w-0 flex-1 content-start gap-0.5 text-sm">
              <span className="flex items-center gap-1 font-medium">
                <span className="truncate">{c.name}</span>
                {keep === c.id && <Check className="size-4 shrink-0 text-primary" aria-hidden />}
              </span>
              {summary(c).map((s) => (
                <span key={s} className="truncate text-muted-foreground">
                  {s}
                </span>
              ))}
              {keep === c.id && (
                <span className="text-xs font-medium text-primary">{t("contacts.merge.kept")}</span>
              )}
            </span>
          </label>
        ))}
      </fieldset>
      <Button
        className="h-(--control-sm) w-fit rounded-full px-5"
        disabled={merge.isPending || !keep}
        onClick={() =>
          merge.mutate(
            { keep, merge: group.contacts.map((c) => c.id).filter((id) => id !== keep) },
            {
              onSuccess: (c) => {
                toast.success(t("contacts.merge.done", { name: c.name }));
                onMerged?.();
              },
              onError: (e) => toast.error(errorMessage(e, t)),
            },
          )
        }
      >
        {merge.isPending ? <Loader2 className="animate-spin" /> : <Merge />}
        {t("contacts.merge.action", { count: group.contacts.length })}
      </Button>
    </section>
  );
}
