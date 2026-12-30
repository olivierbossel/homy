import { useRewards } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { Trophy } from "lucide-react";
import { useTranslation } from "react-i18next";

/** Today: a pill with what waits for this member's OK and the prizes they have to give. */
export function RewardsPill() {
  const { t } = useTranslation();
  const page = useRewards().data;
  const count = (page?.to_approve.length ?? 0) + (page?.to_give.length ?? 0);
  if (count === 0) return null;
  return (
    <Link
      to="/rewards"
      className="inline-flex h-(--control-sm) items-center gap-2 rounded-full bg-card px-4 text-sm ring-1 ring-border transition hover:bg-accent"
    >
      <Trophy className="size-4 text-muted-foreground" />
      {t("rewards.pill", { count })}
    </Link>
  );
}
