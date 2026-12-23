import { Link, useRouterState } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";
import { MONEY_SECTIONS, type MoneySection, moneyPath } from "./sections";

/** The section of Money the current URL shows. */
export function useMoneySection(): MoneySection | "overview" {
  const path = useRouterState({ select: (s) => s.location.pathname });
  const part = path.replace(/^\/money\/?/, "").split("/")[0];
  return (MONEY_SECTIONS as readonly string[]).includes(part ?? "")
    ? (part as MoneySection)
    : "overview";
}

/** Money's title, its sections and the current section's actions. */
export function MoneyHeader({ children }: { children?: ReactNode }) {
  const { t } = useTranslation();
  const current = useMoneySection();
  return (
    <header className="grid gap-4 px-2 pt-4 pb-2 lg:pt-10">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <h1 className="min-w-0 text-4xl font-light tracking-tight">{t("nav.money")}</h1>
        {children}
      </div>
      <nav
        aria-label={t("money.sections")}
        className="-mx-2 overflow-x-auto px-2 [scrollbar-width:none]"
      >
        <ul className="flex w-max gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
          {(["overview", ...MONEY_SECTIONS] as const).map((s) => (
            <li key={s}>
              <Link
                to={moneyPath(s)}
                aria-current={current === s ? "page" : undefined}
                className={cn(
                  "inline-flex h-9 items-center rounded-full px-4 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring",
                  current === s && "bg-background text-foreground shadow-sm",
                )}
              >
                {t(`money.section.${s}`)}
              </Link>
            </li>
          ))}
        </ul>
      </nav>
    </header>
  );
}
