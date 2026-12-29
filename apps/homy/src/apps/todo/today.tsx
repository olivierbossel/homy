import { dueCount, useMyTodos } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { SquareCheckBig } from "lucide-react";
import { useTranslation } from "react-i18next";

/** Today: a pill with the member's tasks that are due today or late. */
export function TodoPill() {
  const { t } = useTranslation();
  const count = dueCount(useMyTodos().data ?? []);
  if (count === 0) return null;
  return (
    <Link
      to="/todo"
      className="inline-flex h-(--control-sm) items-center gap-2 rounded-full bg-card px-4 text-sm ring-1 ring-border transition hover:bg-accent"
    >
      <SquareCheckBig className="size-4 text-muted-foreground" />
      {t("todo.due", { count })}
    </Link>
  );
}
