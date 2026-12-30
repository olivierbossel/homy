import { formatMoney, type PrizeDraft, useAppEnabled, useCurrentHousehold } from "@homy/core";
import { cn } from "cn";
import { Gift } from "lucide-react";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

/** What is won, in words: the prize, or the amount in the household's currency. */
export function usePrize(): (amountMinor?: number | null, prize?: string | null) => string {
  const { i18n } = useTranslation();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  return (amountMinor, prize) =>
    prize || (amountMinor ? formatMoney(amountMinor, currency, i18n.language) : "");
}

/** The reward of a chore, a task or a challenge, beside it. Nothing without one, or without the app. */
export function PrizeBadge({
  amountMinor,
  prize,
  className,
}: {
  amountMinor?: number | null;
  prize?: string | null;
  className?: string;
}) {
  const { t } = useTranslation();
  const on = useAppEnabled("rewards");
  const text = usePrize()(amountMinor, prize);
  if (!on || !text) return null;
  return (
    <span
      className={cn(
        "inline-flex max-w-40 shrink-0 items-center gap-1.5 rounded-full bg-secondary px-2.5 py-1 text-sm text-foreground tabular-nums sm:max-w-64",
        className,
      )}
    >
      <Gift className="size-3.5 shrink-0 opacity-70" aria-hidden />
      <span className="sr-only">{t("rewards.prize")} </span>
      <span className="truncate">{text}</span>
    </span>
  );
}

/** What is won: nothing, money, or anything in words. */
export function RewardField({
  value,
  currency,
  required,
  locked,
  hint,
  onChange,
  onDone,
}: {
  value: PrizeDraft;
  currency: string;
  /** There is always something to win. */
  required?: boolean;
  locked?: boolean;
  hint?: string;
  onChange: (v: PrizeDraft) => void;
  /** It is complete: a kind was picked, or the field left. For what is saved at once. */
  onDone?: (v: PrizeDraft) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const kinds: PrizeDraft["kind"][] = required ? ["money", "words"] : ["none", "money", "words"];
  const words = value.kind === "words";
  return (
    <div className="grid gap-2">
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="grid min-w-0 content-start gap-2">
          <Label htmlFor={`${id}-kind`}>{t("rewards.prize")}</Label>
          <Select
            value={value.kind}
            disabled={locked}
            onValueChange={(v) => {
              const next = { kind: v as PrizeDraft["kind"], text: "" };
              onChange(next);
              onDone?.(next);
            }}
          >
            <SelectTrigger id={`${id}-kind`} className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {kinds.map((k) => (
                <SelectItem key={k} value={k}>
                  {t(`rewards.prizeKinds.${k}`)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        {value.kind !== "none" && (
          <div className="grid min-w-0 content-start gap-2 animate-in fade-in-0 motion-reduce:animate-none">
            <Label htmlFor={`${id}-what`}>
              {words ? t("rewards.words") : t("rewards.amount", { currency })}
            </Label>
            <Input
              id={`${id}-what`}
              key={value.kind}
              inputMode={words ? "text" : "decimal"}
              value={value.text}
              maxLength={words ? 200 : 12}
              placeholder={words ? t("rewards.wordsPlaceholder") : "5.00"}
              readOnly={locked}
              onChange={(e) => onChange({ ...value, text: e.target.value })}
              onBlur={() => onDone?.(value)}
            />
          </div>
        )}
      </div>
      {hint && value.kind !== "none" && <p className="text-sm text-muted-foreground">{hint}</p>}
    </div>
  );
}
