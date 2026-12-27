import { type Approval, useApprovals, useDecideApproval, usePhotoImage } from "@homy/core";
import { FileText, ShieldCheck } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useObjectUrl } from "@/components/file-preview";
import { TodayPanel } from "@/components/today-panel";
import { Button } from "@/components/ui/button";
import { errorMessage } from "@/lib/errors";

/** On Today, for guardians: a child's uploads waiting to be shared with the Family. */
export function ApprovalsPanel() {
  const { t } = useTranslation();
  const approvals = useApprovals();
  const items = approvals.data ?? [];
  if (!items.length) return null;
  const names = [...new Set(items.map((a) => a.owner_name))].join(", ");
  return (
    <TodayPanel
      id="approvals"
      icon={<ShieldCheck />}
      title={t("approvals.title")}
      to={items[0]?.kind === "photo" ? "/photos" : "/documents"}
    >
      <p className="mb-3 text-sm text-muted-foreground">{t("approvals.hint", { name: names })}</p>
      <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
        {items.slice(0, 6).map((a) => (
          <ApprovalRow key={`${a.kind}-${a.id}`} a={a} />
        ))}
      </ul>
    </TodayPanel>
  );
}

function ApprovalRow({ a }: { a: Approval }) {
  const { t } = useTranslation();
  const decide = useDecideApproval();
  const thumb = useObjectUrl(usePhotoImage(a.kind === "photo" ? a.id : null, true).data);
  const run = (approve: boolean) =>
    decide.mutate(
      { kind: a.kind, id: a.id, approve },
      {
        onSuccess: () =>
          toast.success(
            approve ? t("approvals.shared") : t("approvals.kept", { name: a.owner_name }),
          ),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  return (
    <li className="flex flex-wrap items-center gap-3 rounded-2xl px-2 py-2.5">
      <span className="grid size-11 shrink-0 place-items-center overflow-hidden rounded-xl bg-secondary">
        {thumb ? (
          <img src={thumb} alt="" className="size-full object-cover" />
        ) : (
          <FileText className="size-4 text-muted-foreground" />
        )}
      </span>
      <span className="min-w-0 flex-1 basis-40">
        <span className="block truncate text-sm font-medium">{a.title}</span>
        <span className="block truncate text-xs text-muted-foreground">
          {t(`approvals.${a.kind}`)} · {a.owner_name}
        </span>
      </span>
      <span className="flex gap-2 max-sm:w-full max-sm:*:flex-1">
        <Button size="sm" variant="outline" disabled={decide.isPending} onClick={() => run(false)}>
          {t("approvals.keep")}
        </Button>
        <Button
          size="sm"
          disabled={decide.isPending}
          onClick={() => run(true)}
          aria-label={`${t("approvals.share")}: ${a.title}`}
        >
          {t("approvals.share")}
        </Button>
      </span>
    </li>
  );
}
