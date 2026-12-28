import {
  CHORE_REPEATS,
  type Chore,
  type ChoreRepeats,
  formatDate,
  formatMoney,
  isoDay,
  type Pocket,
  parseMoney,
  useAddPocketEntry,
  useArchiveChore,
  useChores,
  useCreateChore,
  useCurrentHousehold,
  useDecideChore,
  useMe,
  useMembers,
  usePocketEntries,
  usePockets,
  useSetAllowance,
  useTickChore,
  useUpdateChore,
} from "@homy/core";
import { Check, Clock, ListChecks, Pencil, PiggyBank, Plus, Trash2, Undo2, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { PageHeader, PlaceMenu } from "@/components/page-bar";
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
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";

/** Parents are the owner and admins: they set chores, approve ticks and manage pocket money. */
function useIsParent() {
  const role = useMe().data?.role;
  return role === "owner" || role === "admin";
}

export function ChoresPage() {
  const { t } = useTranslation();
  const parent = useIsParent();
  const [tab, setTab] = useState<"chores" | "pocket">("chores");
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
        place={
          <PlaceMenu
            label={t(tab === "chores" ? "chores.tabChores" : "chores.tabPocket")}
            items={(["chores", "pocket"] as const).map((v) => ({
              label: t(v === "chores" ? "chores.tabChores" : "chores.tabPocket"),
              checked: tab === v,
              onSelect: () => setTab(v),
            }))}
          />
        }
        main={
          parent &&
          tab === "chores" && {
            label: t("chores.new"),
            shortLabel: t("chores.newShort"),
            icon: Plus,
            onSelect: () => setEditing("new"),
          }
        }
      />

      <Tabs value={tab} onValueChange={(v) => setTab(v as "chores" | "pocket")} className="px-1">
        <TabsList>
          <TabsTrigger value="chores">{t("chores.tabChores")}</TabsTrigger>
          <TabsTrigger value="pocket">{t("chores.tabPocket")}</TabsTrigger>
        </TabsList>
      </Tabs>

      {tab === "chores" ? (
        <ChoreBoard parent={parent} onEdit={setEditing} onNew={() => setEditing("new")} />
      ) : (
        <PocketMoney parent={parent} />
      )}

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
  const { t, i18n } = useTranslation();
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
                    {p.reward_minor > 0 &&
                      ` · ${formatMoney(p.reward_minor, p.currency, i18n.language)}`}
                  </span>
                </span>
                <Button
                  variant="outline"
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
  const { t, i18n } = useTranslation();
  const me = useMe().data?.user.id;
  const tick = useTickChore();
  const status = chore.done?.status;
  const mine = !chore.assignee_id || chore.assignee_id === me;
  const canTick =
    parent || (mine && (!status || (status === "pending" && chore.done?.done_by === me)));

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
              chore.reward_minor > 0 &&
                formatMoney(chore.reward_minor, chore.currency, i18n.language),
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
  const { t, i18n } = useTranslation();
  const id = useId();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const members = useMembers().data ?? [];
  const create = useCreateChore();
  const update = useUpdateChore();
  const archive = useArchiveChore();
  const [title, setTitle] = useState(chore?.title ?? "");
  const [who, setWho] = useState(chore?.assignee_id ?? "anyone");
  const [reward, setReward] = useState(
    chore && chore.reward_minor > 0 ? String(chore.reward_minor / 100) : "",
  );
  const [repeats, setRepeats] = useState<ChoreRepeats>((chore?.repeats as ChoreRepeats) ?? "daily");
  const busy = create.isPending || update.isPending || archive.isPending;

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    const reward_minor = reward.trim() ? parseMoney(reward, currency) : 0;
    if (reward_minor === null) return toast.error(t("errors.generic"));
    const assignee_id = who === "anyone" ? null : who;
    const body = { title: title.trim(), assignee_id, reward_minor, repeats };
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
                      <SelectItem key={m.user_id} value={m.user_id}>
                        {m.name}
                      </SelectItem>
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
          <div className="grid gap-2">
            <Label htmlFor={`${id}-reward`}>
              {t("chores.reward")} ({currency})
            </Label>
            <Input
              id={`${id}-reward`}
              inputMode="decimal"
              value={reward}
              onChange={(e) => setReward(e.target.value)}
              placeholder={formatMoney(0, currency, i18n.language)}
            />
            <p className="text-sm text-muted-foreground">{t("chores.rewardHint")}</p>
          </div>
          <DialogFooter className="gap-2 sm:justify-between">
            {chore ? (
              <Button type="button" variant="ghost" onClick={remove} disabled={busy}>
                <Trash2 />
                {t("chores.remove")}
              </Button>
            ) : (
              <span />
            )}
            <Button type="submit" disabled={busy || !title.trim()}>
              {t("chores.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function PocketMoney({ parent }: { parent: boolean }) {
  const { t } = useTranslation();
  const pockets = usePockets();
  if (pockets.isPending) return <Skeleton className="h-40 rounded-3xl" />;
  const list = pockets.data ?? [];
  if (list.length === 0) {
    return (
      <section className="panel flex flex-col items-center gap-3 px-6 py-14 text-center">
        <span className="tile size-12 [&_svg]:size-5" style={tileStyle("chores")}>
          <PiggyBank strokeWidth={1.75} />
        </span>
        <p className="max-w-sm text-sm text-muted-foreground">{t("pocket.noChildren")}</p>
      </section>
    );
  }
  return (
    <div className="grid gap-(--gutter) lg:grid-cols-2">
      {list.map((p) => (
        <PocketCard key={p.user_id} pocket={p} parent={parent} />
      ))}
    </div>
  );
}

type EntryMode = "add" | "spend" | "allowance" | null;

function PocketCard({ pocket, parent }: { pocket: Pocket; parent: boolean }) {
  const { t, i18n } = useTranslation();
  const entries = usePocketEntries(pocket.user_id);
  const setAllowance = useSetAllowance();
  const [mode, setMode] = useState<EntryMode>(null);
  const money = (v: number) => formatMoney(v, pocket.currency, i18n.language);
  const a = pocket.allowance;

  const stop = () =>
    setAllowance.mutate(
      { userId: pocket.user_id, allowance: null },
      {
        onSuccess: () => toast.success(t("pocket.saved")),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  return (
    <section className="panel grid gap-5 p-(--panel-pad)" aria-label={pocket.name}>
      <div className="flex items-center gap-4">
        <span className="tile size-12 [&_svg]:size-5" style={tileStyle("chores")}>
          <PiggyBank strokeWidth={1.75} />
        </span>
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm text-muted-foreground">
            {pocket.name} · {t("pocket.balance")}
          </p>
          <p className="numeral text-4xl tabular-nums" data-testid="pocket-balance">
            {money(pocket.balance_minor)}
          </p>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="text-muted-foreground">
          {a
            ? `${t("pocket.allowanceEvery", { amount: money(a.amount_minor), every: t(`pocket.${a.every}`) })} · ${t("pocket.nextPay", { date: formatDate(a.next_on, i18n.language) })}`
            : t("pocket.allowanceNone")}
        </span>
      </div>

      <div className="flex flex-wrap gap-2">
        {parent && (
          <Button size="sm" className="rounded-full" onClick={() => setMode("add")}>
            <Plus />
            {t("pocket.add")}
          </Button>
        )}
        <Button
          size="sm"
          variant="outline"
          className="rounded-full"
          onClick={() => setMode("spend")}
        >
          {t("pocket.spent")}
        </Button>
        {parent && (
          <Button
            size="sm"
            variant="outline"
            className="rounded-full"
            onClick={() => setMode("allowance")}
          >
            {t("pocket.setAllowance")}
          </Button>
        )}
        {parent && a && (
          <Button
            size="sm"
            variant="ghost"
            className="rounded-full"
            onClick={stop}
            disabled={setAllowance.isPending}
          >
            {t("pocket.stopAllowance")}
          </Button>
        )}
      </div>

      <div>
        <h3 className="mb-2 text-sm font-medium text-muted-foreground">{t("pocket.history")}</h3>
        {(entries.data ?? []).length === 0 ? (
          <p className="text-sm text-muted-foreground">{t("pocket.historyEmpty")}</p>
        ) : (
          <ul className="grid gap-1.5 text-sm">
            {(entries.data ?? []).slice(0, 12).map((e) => (
              <li key={e.id} className="flex items-baseline gap-3">
                <span className="w-16 shrink-0 whitespace-nowrap text-muted-foreground tabular-nums">
                  {formatDate(e.on_date, i18n.language, { day: "numeric", month: "short" })}
                </span>
                <span className="min-w-0 flex-1 truncate">
                  {e.note || t(`pocket.kinds.${e.kind}`)}
                </span>
                <span className={cn("tabular-nums", e.amount_minor < 0 && "text-muted-foreground")}>
                  {e.amount_minor > 0 ? "+" : ""}
                  {money(e.amount_minor)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>

      {mode === "allowance" && <AllowanceDialog pocket={pocket} onClose={() => setMode(null)} />}
      {(mode === "add" || mode === "spend") && (
        <EntryDialog pocket={pocket} spend={mode === "spend"} onClose={() => setMode(null)} />
      )}
    </section>
  );
}

function EntryDialog({
  pocket,
  spend,
  onClose,
}: {
  pocket: Pocket;
  spend: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const add = useAddPocketEntry();
  const [amount, setAmount] = useState("");
  const [note, setNote] = useState("");

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    const minor = parseMoney(amount, pocket.currency);
    if (!minor) return toast.error(t("errors.generic"));
    add.mutate(
      { userId: pocket.user_id, amount_minor: minor, kind: spend ? "spend" : "gift", note },
      {
        onSuccess: () => {
          toast.success(t("pocket.saved"));
          onClose();
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form onSubmit={save} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>
              {spend ? t("pocket.spent") : t("pocket.add")} · {pocket.name}
            </DialogTitle>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-amount`}>
              {t("pocket.amount")} ({pocket.currency})
            </Label>
            <Input
              id={`${id}-amount`}
              inputMode="decimal"
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              required
              autoFocus
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-note`}>{t("pocket.note")}</Label>
            <Input id={`${id}-note`} value={note} onChange={(e) => setNote(e.target.value)} />
          </div>
          <DialogFooter>
            <Button type="submit" disabled={add.isPending || !amount.trim()}>
              {t("chores.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function AllowanceDialog({ pocket, onClose }: { pocket: Pocket; onClose: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const set = useSetAllowance();
  const a = pocket.allowance;
  const [amount, setAmount] = useState(a ? String(a.amount_minor / 100) : "");
  const [every, setEvery] = useState<"week" | "month">((a?.every as "week" | "month") ?? "week");
  const [next, setNext] = useState(a?.next_on ?? isoDay());

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    const minor = parseMoney(amount, pocket.currency);
    if (!minor || minor <= 0) return toast.error(t("errors.generic"));
    set.mutate(
      { userId: pocket.user_id, allowance: { amount_minor: minor, every, next_on: next } },
      {
        onSuccess: () => {
          toast.success(t("pocket.saved"));
          onClose();
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form onSubmit={save} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>
              {t("pocket.setAllowance")} · {pocket.name}
            </DialogTitle>
          </DialogHeader>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor={`${id}-amount`}>
                {t("pocket.amount")} ({pocket.currency})
              </Label>
              <Input
                id={`${id}-amount`}
                inputMode="decimal"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                required
                autoFocus
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${id}-every`}>{t("pocket.every")}</Label>
              <Select value={every} onValueChange={(v) => setEvery(v as "week" | "month")}>
                <SelectTrigger id={`${id}-every`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="week">{t("pocket.week")}</SelectItem>
                  <SelectItem value="month">{t("pocket.month")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-next`}>{t("pocket.firstPay")}</Label>
            <Input
              id={`${id}-next`}
              type="date"
              value={next}
              onChange={(e) => setNext(e.target.value)}
              required
            />
          </div>
          <DialogFooter>
            <Button type="submit" disabled={set.isPending || !amount.trim()}>
              {t("chores.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
