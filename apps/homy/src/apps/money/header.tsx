import { Link, useNavigate, useRouterState } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { PageHeader, PlaceMenu } from "@/components/page-bar";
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

/** Money's title, its sections and the current section's actions; the rest as `PageHeader`. */
export function MoneyHeader({
  detail,
  ...props
}: { /** What the section shows (a month), beside its name in the bar. */ detail?: string } & Pick<
  React.ComponentProps<typeof PageHeader>,
  "main" | "extra" | "actions" | "search" | "barTools" | "children"
>) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const current = useMoneySection();
  const sections = ["overview", ...MONEY_SECTIONS] as const;
  return (
    <PageHeader
      {...props}
      title={t("nav.money")}
      place={
        <PlaceMenu
          label={[t(`money.section.${current}`), detail].filter(Boolean).join(" · ")}
          items={sections.map((s) => ({
            label: t(`money.section.${s}`),
            checked: s === current,
            onSelect: () => void navigate({ to: moneyPath(s) }),
          }))}
        />
      }
      below={
        <nav
          aria-label={t("money.sections")}
          className="-mx-2 overflow-x-auto px-2 [scrollbar-width:none]"
        >
          <ul className="flex w-max gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
            {sections.map((s) => (
              <li key={s}>
                <Link
                  to={moneyPath(s)}
                  aria-current={current === s ? "page" : undefined}
                  className={cn(
                    "inline-flex h-(--control-sm) items-center rounded-full px-4 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground",
                    current === s && "bg-background text-foreground shadow-sm",
                  )}
                >
                  {t(`money.section.${s}`)}
                </Link>
              </li>
            ))}
          </ul>
        </nav>
      }
    />
  );
}
