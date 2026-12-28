import {
  currencyDigits,
  type MoneySettings,
  parseMoney,
  useCurrentHousehold,
  useMoneySettings,
  useSetMoneySettings,
} from "@homy/core";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Group, Toggle } from "@/components/settings-fields";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";

const KINDS = [
  "category_spike",
  "new_recurring",
  "price_increase",
  "double_charge",
  "large_transaction",
  "low_balance",
] as const;

/** My Money preferences, at Settings → Money: which alerts, and what goes to my chats. */
export function MoneyPreferencesPanel() {
  const { t } = useTranslation();
  const ids = useId();
  const mine = useMoneySettings().data;
  const save = useSetMoneySettings();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const digits = currencyDigits(currency);
  const [s, setS] = useState<MoneySettings | null>(null);
  const [large, setLarge] = useState("");
  useEffect(() => {
    if (!mine) return;
    setS(mine);
    setLarge((mine.large_minor / 10 ** digits).toFixed(digits));
  }, [mine, digits]);
  if (!s || !mine) return null;

  const update = (next: MoneySettings) => {
    setS(next);
    save.mutate(next, {
      onSuccess: () => toast.success(t("insights.settings.saved"), { id: "money-prefs" }),
      onError: (e) => {
        toast.error(errorMessage(e, t));
        setS(mine);
      },
    });
  };
  const set = <K extends keyof MoneySettings>(k: K, v: MoneySettings[K]) =>
    update({ ...s, [k]: v });
  const saveLarge = () => {
    const v = parseMoney(large, currency);
    if (v === null || v <= 0) {
      toast.error(t("validation.required"));
      return;
    }
    if (v !== s.large_minor) set("large_minor", v);
  };

  return (
    <div className="grid gap-8">
      <Group title={t("insights.settings.which")}>
        {KINDS.map((k) => (
          <Toggle
            key={k}
            label={t(`insights.settings.kind.${k}`)}
            hint={t(`insights.settings.kindHint.${k}`)}
            checked={s[k]}
            disabled={save.isPending}
            onChange={(v) => set(k, v)}
          />
        ))}
        <div className="grid gap-2">
          <Label htmlFor={`${ids}-large`}>
            {t("insights.settings.large")} ({currency})
          </Label>
          <Input
            id={`${ids}-large`}
            inputMode="decimal"
            value={large}
            disabled={!s.large_transaction}
            onChange={(e) => setLarge(e.target.value)}
            onBlur={saveLarge}
            onKeyDown={(e) => e.key === "Enter" && saveLarge()}
            className="h-11 max-w-48 rounded-xl"
          />
        </div>
      </Group>
      <Group title={t("insights.settings.chat")}>
        <Toggle
          label={t("insights.settings.push")}
          hint={t("insights.settings.pushHint")}
          checked={s.push_alerts}
          disabled={save.isPending}
          onChange={(v) => set("push_alerts", v)}
        />
        <Toggle
          label={t("insights.settings.review")}
          hint={t("insights.settings.reviewHint")}
          checked={s.monthly_review}
          disabled={save.isPending}
          onChange={(v) => set("monthly_review", v)}
        />
      </Group>
    </div>
  );
}
