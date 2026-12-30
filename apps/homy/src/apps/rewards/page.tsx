import {
  formatDate,
  type RewardOffer,
  type RewardPage,
  type RewardWin,
  useDecideReward,
  useEndReward,
  useGiveReward,
  useMe,
  useRewardProgress,
  useRewardReached,
  useRewards,
  useTakeBackReward,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import {
  CalendarHeart,
  Check,
  ExternalLink,
  Flame,
  Gift,
  ListChecks,
  type LucideIcon,
  Minus,
  Pencil,
  Plus,
  SquareCheckBig,
  Target,
  Trash2,
  Trophy,
  Undo2,
  Users,
  X,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { PageHeader, PlaceMenu } from "@/components/page-bar";
import { MemberPicture } from "@/components/person";
import { PrizeBadge, usePrize } from "@/components/prize";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { OfferDialog } from "./offer-dialog";
import { PocketCard } from "./pocket";

/** The wins shown until the member asks for all of them. */
const SHOWN = 10;

const ICONS: Record<RewardOffer["source"], LucideIcon> = {
  chore: ListChecks,
  todo: SquareCheckBig,
  challenge: Target,
  streak: Flame,
  family: Users,
};

/** Runs a change, and says what happened. Awaited: the row may be gone when the answer comes. */
function useRun() {
  const { t } = useTranslation();
  return (change: Promise<unknown>, said?: string) =>
    void change
      .then(() => said && toast.success(said))
      .catch((e: unknown) => toast.error(errorMessage(e, t)));
}

export function RewardsPage() {
  const { t } = useTranslation();
  const me = useMe().data;
  const parent = me?.role === "owner" || me?.role === "admin";
  const offers = parent || me?.policy?.profile === "adult";
  const [member, setMember] = useState<string | null>(null);
  const [editing, setEditing] = useState<RewardOffer | "new" | null>(null);
  const page = useRewards(member);
  // The people stay while the page of another one loads.
  const people = useRewards().data?.people ?? [];
  const myId = me?.user.id ?? "";
  const shown = member ?? myId;
  useOpenParam("/rewards", undefined, {
    new: () => {
      if (offers) setEditing("new");
    },
  });
  const label = (p: (typeof people)[number]) => (p.user_id === myId ? t("rewards.me") : p.name);
  const pick = (id: string) => setMember(id === myId ? null : id);
  const current = people.find((p) => p.user_id === shown);

  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("rewards.title")}
        place={
          people.length > 1 &&
          current && (
            <PlaceMenu
              label={label(current)}
              items={people.map((p) => ({
                id: p.user_id,
                label: label(p),
                mark: <MemberPicture userId={p.user_id} name={p.name} />,
                checked: p.user_id === shown,
                onSelect: () => pick(p.user_id),
              }))}
            />
          )
        }
        main={
          offers && {
            label: t("rewards.new"),
            shortLabel: t("rewards.newShort"),
            icon: Plus,
            onSelect: () => setEditing("new"),
          }
        }
      />
      {people.length > 1 && (
        <Tabs value={shown} onValueChange={pick} className="min-w-0 overflow-x-auto px-1">
          <TabsList aria-label={t("rewards.whose")}>
            {people.map((p) => (
              <TabsTrigger key={p.user_id} value={p.user_id}>
                <MemberPicture userId={p.user_id} name={p.name} />
                {label(p)}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
      )}
      {page.data ? (
        <Content
          key={page.data.member.user_id}
          page={page.data}
          own={page.data.member.user_id === myId}
          parent={parent}
          onEdit={setEditing}
          onNew={offers ? () => setEditing("new") : undefined}
        />
      ) : (
        <div className="panel grid gap-3 p-(--panel-pad)">
          <Skeleton className="h-10 rounded-xl" />
          <Skeleton className="h-10 rounded-xl" />
        </div>
      )}
      {editing && (
        <OfferDialog
          offer={editing === "new" ? null : editing}
          parent={parent}
          member={shown}
          onClose={() => setEditing(null)}
        />
      )}
    </div>
  );
}

function Content({
  page,
  own,
  parent,
  onEdit,
  onNew,
}: {
  page: RewardPage;
  /** The member looks at their own page. */
  own: boolean;
  parent: boolean;
  onEdit: (o: RewardOffer) => void;
  onNew?: () => void;
}) {
  const { t } = useTranslation();
  const [all, setAll] = useState(false);
  const id = page.member.user_id;
  // On a child's page, what is about them; on their own, a parent sees everything they have to do.
  const about = (w: RewardWin) => own || w.user_id === id || w.source === "family";
  const toApprove = page.to_approve.filter(about);
  const toGive = page.to_give.filter(about);
  const mayHandle = parent || (own && !page.member.is_child);
  const won = all ? page.won : page.won.slice(0, SHOWN);

  return (
    <div className="grid min-w-0 items-start gap-(--gutter) lg:grid-cols-[minmax(0,1fr)_minmax(18rem,24rem)]">
      <div className="grid min-w-0 gap-(--gutter)">
        {toApprove.length > 0 && (
          <Panel title={t("rewards.toApprove")}>
            {toApprove.map((w) => (
              <ApproveRow key={w.id} win={w} />
            ))}
          </Panel>
        )}
        {toGive.length > 0 && (
          <Panel title={t("rewards.toGive")}>
            {toGive.map((w) => (
              <WonRow key={w.id} win={w} mayHandle named />
            ))}
          </Panel>
        )}
        {page.to_win.length === 0 ? (
          <section className="panel flex flex-col items-center gap-3 px-6 py-14 text-center">
            <span className="tile size-12 [&_svg]:size-5" style={tileStyle("rewards")}>
              <Trophy strokeWidth={1.75} />
            </span>
            <p className="text-lg font-medium">{t("rewards.toWinEmptyTitle")}</p>
            <p className="max-w-sm text-sm text-muted-foreground">
              {t(parent ? "rewards.toWinEmptyParent" : "rewards.toWinEmpty")}
            </p>
            {onNew && (
              <Button className="mt-2 rounded-full" onClick={onNew}>
                <Plus />
                {t("rewards.new")}
              </Button>
            )}
          </section>
        ) : (
          <Panel title={t("rewards.toWin")}>
            {page.to_win.map((o) => (
              <OfferRow
                key={`${o.source}-${o.id}`}
                offer={o}
                member={own ? undefined : id}
                parent={parent}
                onEdit={() => onEdit(o)}
              />
            ))}
          </Panel>
        )}
        {own && page.offered.length > 0 && (
          <Panel title={t("rewards.offered")}>
            {page.offered.map((o) => (
              <OfferRow key={o.id} offer={o} others parent={parent} onEdit={() => onEdit(o)} />
            ))}
          </Panel>
        )}
        <Panel title={t("rewards.won")} empty={page.won.length === 0 && t("rewards.wonEmpty")}>
          {won.map((w) => (
            <WonRow
              key={w.id}
              win={w}
              mayHandle={mayHandle && (parent || w.source !== "family")}
              received={own}
            />
          ))}
          {won.length < page.won.length && (
            <li className="px-3 py-2">
              <Button variant="ghost" size="sm" onClick={() => setAll(true)}>
                {t("rewards.showAll", { count: page.won.length })}
              </Button>
            </li>
          )}
        </Panel>
      </div>
      <PocketCard pocket={page.pocket} parent={parent} child={page.member.is_child} />
    </div>
  );
}

function Panel({
  title,
  empty,
  children,
}: {
  title: string;
  empty?: string | false;
  children: ReactNode;
}) {
  return (
    <section className="panel @container min-w-0 overflow-hidden" aria-label={title}>
      <h2 className="px-5 pt-4 pb-1 text-sm font-medium text-muted-foreground sm:px-7">{title}</h2>
      {empty ? (
        <p className="px-5 pt-1 pb-5 text-sm text-muted-foreground sm:px-7">{empty}</p>
      ) : (
        <ul className="divide-y divide-border">{children}</ul>
      )}
    </section>
  );
}

const ROW = "flex flex-wrap items-center gap-x-3 gap-y-2 px-5 py-3.5 sm:px-7";
/** The prize and its button: beside the words, or below them where the panel is narrow, which leaves the menu on top. */
const SIDE =
  "flex min-w-0 flex-wrap items-center gap-x-3 gap-y-2 @max-2xl:order-last @max-2xl:basis-full";
const PRIZE = "@max-2xl:max-w-full @max-2xl:shrink";

function ApproveRow({ win: w }: { win: RewardWin }) {
  const { t } = useTranslation();
  const decide = useDecideReward();
  const run = useRun();
  const answer = (approve: boolean) =>
    run(
      decide.mutateAsync({ id: w.id, approve }),
      t(approve ? "rewards.approved" : "rewards.rejectedNow"),
    );
  return (
    <ItemMenu
      actions={[
        { label: t("rewards.approve"), icon: Check, onSelect: () => answer(true) },
        {
          label: t("rewards.reject"),
          icon: X,
          destructive: true,
          separated: true,
          onSelect: () => answer(false),
        },
      ]}
    >
      <li className={ROW}>
        <MemberPicture userId={w.user_id} name={w.user_name} />
        <span className="min-w-32 flex-1">
          <span className="block font-medium break-words">{w.title}</span>
          <span className="text-sm text-muted-foreground">{w.user_name}</span>
        </span>
        <span className={cn(SIDE, "@max-2xl:pl-9")}>
          <PrizeBadge amountMinor={w.amount_minor} prize={w.prize} className={PRIZE} />
          <span className="flex gap-2">
            <Button
              variant="destructive"
              size="sm"
              className="rounded-full"
              disabled={decide.isPending}
              onClick={() => answer(false)}
            >
              <X />
              {t("rewards.reject")}
            </Button>
            <Button
              size="sm"
              className="rounded-full"
              aria-label={t("rewards.approveLabel", { title: w.title, name: w.user_name })}
              disabled={decide.isPending}
              onClick={() => answer(true)}
            >
              <Check />
              {t("rewards.approve")}
            </Button>
          </span>
        </span>
      </li>
    </ItemMenu>
  );
}

function OfferRow({
  offer: o,
  member,
  parent,
  others,
  onEdit,
}: {
  offer: RewardOffer;
  /** The child whose page it is, for a parent. */
  member?: string;
  parent: boolean;
  /** Offered to someone whose page this member doesn't see: only to change or end it. */
  others?: boolean;
  onEdit: () => void;
}) {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();
  const progress = useRewardProgress();
  const reached = useRewardReached();
  const end = useEndReward();
  const run = useRun();
  const day = (d: string) => formatDate(d, i18n.language, { day: "numeric", month: "short" });
  const target = o.target ?? 0;
  const Icon = ICONS[o.source];
  const waiting = o.state === "waiting";

  const count = (n: number) =>
    run(progress.mutateAsync({ id: o.id, count: n, ...(member && { user_id: member }) }));
  const open =
    o.source === "todo"
      ? () => void navigate({ to: "/todo", search: { open: o.id } })
      : o.chore_id
        ? () => void navigate({ to: "/chores" })
        : null;
  const challenge = o.source === "challenge" && !others;
  const byParent = o.source === "family" && o.target == null && parent;
  const actions: ItemActions = [
    challenge &&
      !waiting && {
        label: t(target > 1 ? "rewards.oneMore" : "rewards.done"),
        icon: target > 1 ? Plus : Check,
        onSelect: () => count(Math.min(o.progress + 1, target)),
      },
    challenge &&
      o.progress > 0 && {
        label: t(target > 1 ? "rewards.oneLess" : "rewards.notDone"),
        icon: target > 1 ? Minus : Undo2,
        onSelect: () => count(Math.min(o.progress, target) - 1),
      },
    byParent && {
      label: t("rewards.reached"),
      icon: Check,
      onSelect: () => run(reached.mutateAsync(o.id), t("rewards.approved")),
    },
    open && { label: t("rewards.open"), icon: ExternalLink, onSelect: open },
    o.can_manage && { label: t("rewards.edit"), icon: Pencil, onSelect: onEdit },
    o.can_manage && {
      label: t("rewards.remove"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () => run(end.mutateAsync(o.id), t("rewards.removed")),
    },
  ];
  const counted = !others && target > 1;
  const steps = { done: o.progress, count: target };
  const line = [
    // A streak says "days in a row" with its count.
    !(counted && o.source === "streak") && t(`rewards.sources.${o.source}`),
    others && o.user_name,
    counted &&
      (o.source === "streak"
        ? t(o.repeats === "weekly" ? "rewards.weeksInRow" : "rewards.daysInRow", steps)
        : t(o.source === "family" ? "rewards.choresDone" : "rewards.progress", steps)),
    o.ends_on &&
      t(o.source === "todo" ? "rewards.dueDay" : "rewards.untilDay", { date: day(o.ends_on) }),
    waiting && t("rewards.waiting"),
    o.state === "rejected" && t("rewards.rejected"),
  ].filter(Boolean);
  const more = target > 1 && o.progress + 1 < target;

  return (
    <ItemMenu actions={actions}>
      <li className={ROW}>
        <span className="tile size-9 shrink-0 [&_svg]:size-4" style={tileStyle("rewards")}>
          <Icon strokeWidth={1.75} aria-hidden />
        </span>
        <span className="grid min-w-32 flex-1 gap-1">
          <span className="font-medium break-words">{o.title}</span>
          <span className="text-sm text-muted-foreground">{line.join(" · ")}</span>
          {counted && (
            <span
              aria-hidden
              className="h-1.5 w-full max-w-64 overflow-hidden rounded-full bg-foreground/10"
            >
              <span
                className="block h-full rounded-full bg-brand transition-[width] duration-500 motion-reduce:transition-none"
                style={{ width: `${Math.min(100, (o.progress / target) * 100)}%` }}
              />
            </span>
          )}
        </span>
        <span className={cn(SIDE, "@max-2xl:pl-12")}>
          <PrizeBadge amountMinor={o.amount_minor} prize={o.prize} className={PRIZE} />
          {challenge && !waiting && (
            <Button
              size="sm"
              variant="outline"
              className="rounded-full"
              disabled={progress.isPending}
              aria-label={t(more ? "rewards.oneMoreLabel" : "rewards.doneLabel", {
                title: o.title,
              })}
              onClick={() => count(Math.min(o.progress + 1, target))}
            >
              {more ? <Plus /> : <Check />}
              {t(more ? "rewards.oneMore" : "rewards.done")}
            </Button>
          )}
          {byParent && (
            <Button
              size="sm"
              variant="outline"
              className="rounded-full"
              disabled={reached.isPending}
              aria-label={t("rewards.reachedLabel", { title: o.title })}
              onClick={() => run(reached.mutateAsync(o.id), t("rewards.approved"))}
            >
              <Check />
              {t("rewards.reached")}
            </Button>
          )}
        </span>
        <ItemMenuButton
          actions={actions}
          label={t("itemMenu.actions", { name: o.title })}
          className="size-(--control-sm) text-muted-foreground"
        />
      </li>
    </ItemMenu>
  );
}

function WonRow({
  win: w,
  mayHandle,
  named,
  received,
}: {
  win: RewardWin;
  /** The one who looks may hand it over and take it back. */
  mayHandle?: boolean;
  /** Say whose it is. */
  named?: boolean;
  /** It is the member's own: "received", not "given". */
  received?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const give = useGiveReward();
  const back = useTakeBackReward();
  const run = useRun();
  const day = (d: string) => formatDate(d, i18n.language, { day: "numeric", month: "short" });
  const name = w.source === "family" ? t("rewards.everyone") : w.user_name;
  const toGive = !!w.prize && !w.given_at;
  const word = t(received ? "rewards.received" : "rewards.markGiven");
  const onGive = () => run(give.mutateAsync(w.id), t("rewards.given"));
  const prize = usePrize()(w.amount_minor, w.prize);
  const actions: ItemActions = [
    mayHandle && toGive && { label: word, icon: Gift, onSelect: onGive },
    mayHandle && {
      label: t("rewards.takeBack"),
      icon: Undo2,
      destructive: true,
      separated: true,
      onSelect: () => run(back.mutateAsync(w.id), t("rewards.takenBack")),
    },
  ];
  const line = [
    named ? name : day(w.won_on),
    toGive && !named && t("rewards.toReceive"),
    w.given_at && t("rewards.givenOn", { date: day(w.given_at) }),
  ].filter(Boolean);
  return (
    <ItemMenu actions={actions}>
      <li className={ROW}>
        {named && w.source !== "family" ? (
          <MemberPicture userId={w.user_id} name={w.user_name} />
        ) : (
          <CalendarHeart className="size-4 shrink-0 text-muted-foreground" aria-hidden />
        )}
        <span className="min-w-32 flex-1">
          <span className="block font-medium break-words">{w.title}</span>
          <span className="text-sm text-muted-foreground">{line.join(" · ")}</span>
        </span>
        <span
          className={cn(SIDE, named && w.source !== "family" ? "@max-2xl:pl-9" : "@max-2xl:pl-7")}
        >
          <PrizeBadge amountMinor={w.amount_minor} prize={w.prize} className={PRIZE} />
          {mayHandle && toGive && (
            <Button
              size="sm"
              variant="outline"
              className="rounded-full"
              disabled={give.isPending}
              aria-label={received ? undefined : t("rewards.markGivenLabel", { prize, name })}
              onClick={onGive}
            >
              <Check />
              {word}
            </Button>
          )}
        </span>
        {mayHandle && (
          <ItemMenuButton
            actions={actions}
            label={t("itemMenu.actions", { name: w.title })}
            className="size-(--control-sm) text-muted-foreground"
          />
        )}
      </li>
    </ItemMenu>
  );
}
