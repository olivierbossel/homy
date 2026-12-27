import { useShoppingLists } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { ShoppingBasket } from "lucide-react";
import { useTranslation } from "react-i18next";

/** Today: a pill with the number of items left to buy. */
export function ShoppingPill() {
  const { t } = useTranslation();
  const lists = useShoppingLists(t("shopping.defaultList")).data ?? [];
  const count = lists.reduce((n, l) => n + l.open_count, 0);
  if (count === 0) return null;
  return (
    <Link
      to="/shopping"
      className="inline-flex h-(--control-sm) items-center gap-2 rounded-full bg-card px-4 text-sm ring-1 ring-border transition hover:bg-accent"
    >
      <ShoppingBasket className="size-4 text-muted-foreground" />
      {t("shopping.toBuy", { count })}
    </Link>
  );
}
