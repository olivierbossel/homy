import {
  CHORE_REPEATS,
  type Chore,
  type ChoreRepeats,
  canTickChore,
  prizeDraft,
  readPrize,
  useAppEnabled,
  useArchiveChore,
  useChores,
  useCreateChore,
  useCurrentHousehold,
  useDecideChore,
  useMe,
  useMembers,
  useTickChore,
  useUpdateChore,
} from "@homy/core";
import { Check, Clock, ListChecks, Pencil, Plus, Trash2, Undo2, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { PageHeader } from "@/components/page-bar";
import { MemberItem } from "@/components/person";
import { PrizeBadge, RewardField, usePrize } from "@/components/prize";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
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
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";

/** Parents are the owner and admins: they set chores and approve ticks. */
function useIsParent() {
  const role = useMe().data?.role;
  return role === "owner" || role === "admin";
}

export function ChoresPage() {
  const { t } = useTranslation();
  const parent = useIsParent();
  const [editing, setEditing] = useState<Chore | "new" | null>(null);
  useOpenParam("/chores", undefined, {
    new: () => {
      if (parent) setEditing("new");
    },
  });

  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("chores.title")}
        main={
          parent && {
            label: t("chores.new"),
            shortLabel: t("chores.newShort"),
            icon: Plus,
            onSelect: () => setEditing("new"),
          }
        }
      />

      <ChoreBoard parent={parent} onEdit={setEditing} onNew={() => setEditing("new")} />

      {editing && (
        <ChoreDialog chore={editing === "new" ? null : editing} onClose={() => setEditing(null)} />
      )}
    </div>
  );
}

function ChoreBoard({
  parent,
  onEdit,
  onNew,
}: {
  parent: boolean;
  onEdit: (c: Chore) => void;
  onNew: () => void;
}) {
  const { t } = useTranslation();
  const prizeOf = usePrize();
  const rewards = useAppEnabled("rewards");
  const board = useChores();
  const decide = useDecideChore();

  if (board.isPending) {
    return (
      <div className="panel grid gap-3 p-(--panel-pad)">
        <Skeleton className="h-10 rounded-xl" />
        <Skeleton className="h-10 rounded-xl" />
      </div>
    );
  }
  const { chores = [], pending = [] } = board.data ?? {};
  const groups: [string, Chore[]][] = [
    [t("chores.today"), chores.filter((c) => c.repeats === "daily")],
    [t("chores.thisWeek"), chores.filter((c) => c.repeats === "weekly")],
    [t("chores.oneOff"), chores.filter((c) => c.repeats === "once")],
  ];

  const onDecide = (completionId: string, approve: boolean) =>
    decide.mutate(
      { completionId, approve },
      {
        onSuccess: () => toast.success(approve ? t("chores.approved") : t("chores.rejected")),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  return (
    <>
      {pending.length > 0 && (
        <section className="panel p-(--panel-pad)" aria-labelledby="chores-approve">
          <h2 id="chores-approve" className="mb-3 text-sm font-medium text-muted-foreground">
            {t("chores.toApprove")}
          </h2>
          <ul className="grid gap-2">
            {pending.map((p) => (
              <li key={p.completion_id} className="flex flex-wrap items-center gap-3">
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-medium">{p.title}</span>
                  <span className="text-sm text-muted-foreground">
                    {t("chores.doneBy", { name: p.done_by_name })}
                    {rewards &&
                      (p.reward_prize || p.reward_minor > 0) &&
                      ` · ${prizeOf(p.reward_minor, p.reward_prize)}`}
                  </span>
                </span>
                <Button
                  variant="destructive"
                  size="sm"
                  className="rounded-full"
                  onClick={() => onDecide(p.completion_id, false)}
                  disabled={decide.isPending}
                >
                  <X />
                  {t("chores.reject")}
                </Button>
                <Button
                  size="sm"
                  className="rounded-full"
                  aria-label={t("chores.approveLabel", { title: p.title, name: p.done_by_name })}
                  onClick={() => onDecide(p.completion_id, true)}
                  disabled={decide.isPending}
                >
                  <Check />
                  {t("chores.approve")}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {chores.length === 0 ? (
        <section className="panel flex flex-col items-center gap-3 px-6 py-14 text-center">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("chores")}>
            <ListChecks strokeWidth={1.75} />
          </span>
          <p className="text-lg font-medium">
            {parent ? t("chores.emptyTitle") : t("chores.emptyChild")}
          </p>
          {parent && (
            <>
              <p className="max-w-sm text-sm text-muted-foreground">{t("chores.emptyHint")}</p>
              <Button className="mt-2 rounded-full" onClick={onNew}>
                <Plus />
                {t("chores.new")}
              </Button>
            </>
          )}
        </section>
      ) : (
        groups
          .filter(([, list]) => list.length > 0)
          .map(([label, list]) => (
            <section key={label} className="panel overflow-hidden" aria-label={label}>
              <h2 className="px-5 pt-4 pb-1 text-sm font-medium text-muted-foreground">{label}</h2>
              <ul className="divide-y divide-border">
                {list.map((c) => (
                  <ChoreRow key={c.id} chore={c} parent={parent} onEdit={() => onEdit(c)} />
                ))}
              </ul>
            </section>
          ))
      )}
    </>
  );
}

function ChoreRow({
  chore,
  parent,
  onEdit,
}: {
  chore: Chore;
  parent: boolean;
  onEdit: () => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const tick = useTickChore();
  const status = chore.done?.status;
  const canTick = canTickChore(chore, me, parent);

  const archive = useArchiveChore();
  const toggle = () =>
    tick.mutate(
      { id: chore.id, done: !status },
      { onError: (e) => toast.error(errorMessage(e, t)) },
    );
  // What the chore's context menu (right click, long press) offers.
  const actions: ItemActions = [
    canTick && {
      label: status ? t("chores.undo") : t("chores.done"),
      icon: status ? Undo2 : Check,
      onSelect: toggle,
    },
    parent && { label: t("chores.edit"), icon: Pencil, onSelect: onEdit },
    parent && {
      label: t("chores.remove"),
      icon: Trash2,
      destructive: true,
      separated: true,
      // Awaited: the row unmounts once the board refetches, dropping `mutate` callbacks.
      onSelect: () =>
        archive
          .mutateAsync(chore.id)
          .then(() => toast.success(t("chores.removed")))
          .catch((e) => toast.error(errorMessage(e, t))),
    },
  ];

  return (
    <ItemMenu actions={actions}>
      <li className="flex items-center gap-3 px-5 py-3.5 sm:px-7">
        <button
          type="button"
          aria-pressed={status === "approved" ? true : status === "pending" ? "mixed" : false}
          aria-label={t("chores.markDone", { title: chore.title })}
          disabled={!canTick || tick.isPending}
          onClick={toggle}
          className={cn(
            "flex size-(--control-sm) shrink-0 items-center justify-center rounded-full ring-1 ring-border transition",
            status === "approved" && "bg-primary text-primary-foreground ring-primary",
            status === "pending" && "bg-accent text-foreground",
            status === "rejected" && "text-muted-foreground",
            canTick && !tick.isPending && "hover:bg-accent",
            !canTick && "cursor-default",
          )}
        >
          {status === "approved" && <Check className="size-4" />}
          {status === "pending" && <Clock className="size-4" />}
          {status === "rejected" && <X className="size-4" />}
        </button>
        <span className="min-w-0 flex-1">
          <span
            className={cn(
              "block truncate font-medium",
              status === "approved" && "text-muted-foreground line-through",
            )}
          >
            {chore.title}
          </span>
          <span className="text-sm text-muted-foreground">
            {[
              chore.assignee_name ?? t("chores.anyone"),
              status === "pending" && t("chores.waiting"),
              status === "rejected" && t("chores.rejected"),
              status === "approved" &&
                chore.done &&
                chore.done.done_by !== chore.assignee_id &&
                t("chores.doneBy", { name: chore.done.done_by_name }),
            ]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </span>
        <PrizeBadge amountMinor={chore.reward_minor} prize={chore.reward_prize} />
        {parent && (
          <Button
            variant="ghost"
            size="icon"
            className="rounded-full"
            aria-label={`${t("chores.edit")}: ${chore.title}`}
            onClick={onEdit}
          >
            <Pencil />
          </Button>
        )}
      </li>
    </ItemMenu>
  );
}

function ChoreDialog({ chore, onClose }: { chore: Chore | null; onClose: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const rewards = useAppEnabled("rewards");
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const members = useMembers().data ?? [];
  const create = useCreateChore();
  const update = useUpdateChore();
  const archive = useArchiveChore();
  const [title, setTitle] = useState(chore?.title ?? "");
  const [who, setWho] = useState(chore?.assignee_id ?? "anyone");
  const [reward, setReward] = useState(
    prizeDraft(chore?.reward_minor, chore?.reward_prize, currency),
  );
  const prize = readPrize(reward, currency);
  const [repeats, setRepeats] = useState<ChoreRepeats>((chore?.repeats as ChoreRepeats) ?? "daily");
  const busy = create.isPending || update.isPending || archive.isPending;

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    if (prize === undefined) return;
    const assignee_id = who === "anyone" ? null : who;
    const body = {
      title: title.trim(),
      assignee_id,
      repeats,
      reward_minor: prize?.amount_minor ?? 0,
      reward_prize: prize?.prize ?? null,
    };
    const done = {
      onSuccess: onClose,
      onError: (err: unknown) => toast.error(errorMessage(err, t)),
    };
    if (chore) update.mutate({ id: chore.id, ...body }, done);
    else create.mutate(body, done);
  };

  const remove = () =>
    chore &&
    archive.mutate(chore.id, {
      onSuccess: () => {
        toast.success(t("chores.removed"));
        onClose();
      },
      onError: (err) => toast.error(errorMessage(err, t)),
    });

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form onSubmit={save} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{chore ? t("chores.edit") : t("chores.new")}</DialogTitle>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-title`}>{t("chores.name")}</Label>
            <Input
              id={`${id}-title`}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={t("chores.namePlaceholder")}
              required
              autoFocus
            />
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor={`${id}-who`}>{t("chores.who")}</Label>
              <Select value={who} onValueChange={setWho}>
                <SelectTrigger id={`${id}-who`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="anyone">{t("chores.anyone")}</SelectItem>
                  {members
                    .filter((m) => m.profile !== "guest")
                    .map((m) => (
                      <MemberItem key={m.user_id} userId={m.user_id} name={m.name} />
                    ))}
                </SelectContent>
              </Select>
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${id}-repeats`}>{t("chores.repeats")}</Label>
              <Select value={repeats} onValueChange={(v) => setRepeats(v as ChoreRepeats)}>
                <SelectTrigger id={`${id}-repeats`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {CHORE_REPEATS.map((r) => (
                    <SelectItem key={r} value={r}>
                      {t(`chores.${r}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>
          {rewards && (
            <RewardField
              value={reward}
              currency={currency}
              hint={t("chores.rewardHint")}
              onChange={setReward}
            />
          )}
          <DialogFooter className="gap-2 sm:justify-between">
            {chore ? (
              <Button type="button" variant="destructive-ghost" onClick={remove} disabled={busy}>
                <Trash2 />
                {t("chores.remove")}
              </Button>
            ) : (
              <span />
            )}
            <Button type="submit" disabled={busy || !title.trim() || prize === undefined}>
              {t("chores.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
