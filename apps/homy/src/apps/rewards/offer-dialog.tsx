import {
  isoDay,
  type PrizeDraft,
  prizeDraft,
  REWARD_KINDS,
  type RewardKind,
  type RewardOffer,
  type RewardPrize,
  readPrize,
  useAppEnabled,
  useChores,
  useCurrentHousehold,
  useMe,
  useMembers,
  useOfferReward,
  useUpdateReward,
} from "@homy/core";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { MemberItem } from "@/components/person";
import { RewardField } from "@/components/prize";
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
import { errorMessage } from "@/lib/errors";

const ANYONE = "anyone";

/** Offer a reward, or change one: what for, who can win it, and what is won. */
export function OfferDialog({
  offer,
  parent,
  member,
  onClose,
}: {
  offer: RewardOffer | null;
  /** The owner and admins offer to anyone; the others to themselves. */
  parent: boolean;
  /** Whose page it was opened from. */
  member: string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const me = useMe().data?.user.id ?? "";
  const members = (useMembers().data ?? []).filter((m) => m.profile !== "guest");
  const choresOn = useAppEnabled("chores");
  const chores = (useChores().data?.chores ?? []).filter((c) => c.repeats !== "once");
  const create = useOfferReward();
  const update = useUpdateReward();
  const [kind, setKind] = useState<RewardKind>((offer?.source as RewardKind) ?? "challenge");
  const [title, setTitle] = useState(offer && kind !== "streak" ? offer.title : "");
  const [who, setWho] = useState(offer ? (offer.user_id ?? ANYONE) : parent ? member : me);
  const [counts, setCounts] = useState(offer ? offer.target != null : false);
  const [times, setTimes] = useState(String(offer?.target ?? 1));
  const [chore, setChore] = useState(offer?.chore_id ?? "");
  const [until, setUntil] = useState(offer?.ends_on ?? "");
  const [prize, setPrize] = useState<PrizeDraft>(
    offer ? prizeDraft(offer.amount_minor, offer.prize, currency) : { kind: "money", text: "" },
  );
  const reward = readPrize(prize, currency);
  const counted = kind !== "family" || counts;
  const least = kind === "streak" ? 2 : 1;
  const target = Number(times);
  // A chore is only someone's streak when they are the one who does it.
  const theirs = chores.filter((c) => !c.assignee_id || who === ANYONE || c.assignee_id === who);
  const complete =
    !!reward &&
    (kind === "streak" ? !!offer || theirs.some((c) => c.id === chore) : !!title.trim()) &&
    (!counted || (Number.isInteger(target) && target >= least && target <= 1000));
  const busy = create.isPending || update.isPending;

  const pickKind = (next: RewardKind) => {
    setKind(next);
    setTimes(next === "streak" ? "7" : next === "family" ? "30" : "1");
  };
  const save = (e: React.FormEvent) => {
    e.preventDefault();
    if (!complete) return;
    const done = {
      onSuccess: () => {
        toast.success(t("rewards.saved"));
        onClose();
      },
      onError: (err: unknown) => toast.error(errorMessage(err, t)),
    };
    const common = {
      title: title.trim(),
      reward: reward as RewardPrize,
      ends_on: until || null,
      ...(counted && { target }),
    };
    if (offer) update.mutate({ id: offer.id, ...common }, done);
    else
      create.mutate(
        {
          kind,
          user_id: kind === "family" || who === ANYONE ? null : who,
          chore_id: kind === "streak" ? chore : null,
          ...common,
        },
        done,
      );
  };
  const kinds = REWARD_KINDS.filter(
    (k) => (k !== "family" || parent) && (k !== "streak" || choresOn),
  );

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form onSubmit={save} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{offer ? t("rewards.edit") : t("rewards.new")}</DialogTitle>
          </DialogHeader>
          {!offer && (
            <div className="grid gap-2">
              <Label htmlFor={`${id}-kind`}>{t("rewards.kind")}</Label>
              <Select value={kind} onValueChange={(v) => pickKind(v as RewardKind)}>
                <SelectTrigger id={`${id}-kind`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {kinds.map((k) => (
                    <SelectItem key={k} value={k}>
                      {t(`rewards.kinds.${k}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <p className="text-sm text-muted-foreground">{t(`rewards.kindHints.${kind}`)}</p>
            </div>
          )}
          {kind !== "streak" && (
            <div className="grid gap-2">
              <Label htmlFor={`${id}-title`}>
                {t(kind === "family" ? "rewards.goal" : "rewards.challenge")}
              </Label>
              <Input
                id={`${id}-title`}
                value={title}
                maxLength={200}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={t(
                  kind === "family" ? "rewards.goalPlaceholder" : "rewards.challengePlaceholder",
                )}
                required
                autoFocus
              />
            </div>
          )}
          {!offer && parent && kind !== "family" && (
            <div className="grid gap-2">
              <Label htmlFor={`${id}-who`}>{t("rewards.who")}</Label>
              <Select value={who} onValueChange={setWho}>
                <SelectTrigger id={`${id}-who`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={ANYONE}>{t("rewards.anyone")}</SelectItem>
                  {members.map((m) => (
                    <MemberItem key={m.user_id} userId={m.user_id} name={m.name} />
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}
          {!offer && kind === "streak" && (
            <div className="grid gap-2">
              <Label htmlFor={`${id}-chore`}>{t("rewards.chore")}</Label>
              <Select value={chore} onValueChange={setChore} disabled={theirs.length === 0}>
                <SelectTrigger id={`${id}-chore`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {theirs.map((c) => (
                    <SelectItem key={c.id} value={c.id}>
                      {c.title}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {theirs.length === 0 && (
                <p className="text-sm text-muted-foreground">{t("rewards.noChores")}</p>
              )}
            </div>
          )}
          {!offer && kind === "family" && choresOn && (
            <div className="grid gap-2">
              <Label htmlFor={`${id}-by`}>{t("rewards.reachedBy")}</Label>
              <Select
                value={counts ? "chores" : "parent"}
                onValueChange={(v) => setCounts(v === "chores")}
              >
                <SelectTrigger id={`${id}-by`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="parent">{t("rewards.byParent")}</SelectItem>
                  <SelectItem value="chores">{t("rewards.byChores")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          )}
          <div className="grid gap-4 sm:grid-cols-2">
            {counted && (
              <div className="grid content-start gap-2">
                <Label htmlFor={`${id}-times`}>
                  {t(
                    kind === "streak"
                      ? "rewards.timesInRow"
                      : kind === "family"
                        ? "rewards.choresTogether"
                        : "rewards.times",
                  )}
                </Label>
                <Input
                  id={`${id}-times`}
                  type="number"
                  min={least}
                  max={1000}
                  value={times}
                  onChange={(e) => setTimes(e.target.value)}
                  required
                />
              </div>
            )}
            <div className="grid content-start gap-2">
              <Label htmlFor={`${id}-until`}>{t("rewards.until")}</Label>
              <Input
                id={`${id}-until`}
                type="date"
                min={isoDay()}
                max="9999-12-31"
                value={until}
                onChange={(e) => setUntil(e.target.value)}
              />
            </div>
          </div>
          <RewardField required value={prize} currency={currency} onChange={setPrize} />
          <DialogFooter>
            <Button type="submit" disabled={busy || !complete}>
              {t("rewards.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
