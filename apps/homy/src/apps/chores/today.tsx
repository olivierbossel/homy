import { useChores, useMe } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { ListChecks } from "lucide-react";
import { useTranslation } from "react-i18next";

/** Today: a pill with the chores left for this member (theirs or anyone's), plus ticks to approve. */
export function ChoresPill() {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const board = useChores().data;
  if (!board) return null;
  const left = board.chores.filter(
    (c) => !c.done && (!c.assignee_id || c.assignee_id === me),
  ).length;
  const count = left + board.pending.length;
  if (count === 0) return null;
  return (
    <Link
      to="/chores"
      className="inline-flex h-(--control-sm) items-center gap-2 rounded-full bg-card px-4 text-sm ring-1 ring-border transition hover:bg-accent"
    >
      <ListChecks className="size-4 text-muted-foreground" />
      {board.pending.length > 0 && left === 0
        ? `${t("chores.toApprove")} · ${board.pending.length}`
        : t("chores.leftToday", { count: left })}
    </Link>
  );
}
