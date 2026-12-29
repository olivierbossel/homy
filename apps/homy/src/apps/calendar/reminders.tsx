import {
  MAX_REMINDER_MINUTES,
  MAX_REMINDERS,
  normalizeReminders,
  REMINDER_PRESETS,
  REMINDER_UNITS,
  type ReminderUnit,
  reminderParts,
} from "@homy/core";
import type { TFunction } from "i18next";
import { Bell, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { cn } from "@/lib/utils";

export function reminderLabel(t: TFunction, minutes: number): string {
  if (minutes === 0) return t("calendar.reminders.atStart");
  const { count, unit } = reminderParts(minutes);
  return t(`calendar.reminders.before.${unit}`, { count });
}

/** A list of reminders (minutes before start): presets, or a custom count and unit. */
export function RemindersField({
  value,
  onChange,
  label,
  hint,
  disabled,
  className,
}: {
  value: number[];
  onChange: (v: number[]) => void;
  label?: string;
  hint?: string;
  disabled?: boolean;
  className?: string;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const [custom, setCustom] = useState(false);
  const [count, setCount] = useState("1");
  const [unit, setUnit] = useState<ReminderUnit>("hours");
  const list = normalizeReminders(value);
  const full = list.length >= MAX_REMINDERS;
  const presets = REMINDER_PRESETS.filter((m) => !list.includes(m));
  const customMinutes = Number(count) * REMINDER_UNITS[unit];
  const customOk =
    Number.isInteger(Number(count)) &&
    Number(count) > 0 &&
    customMinutes <= MAX_REMINDER_MINUTES &&
    !list.includes(customMinutes);

  const add = (m: number) => onChange(normalizeReminders([...list, m]));

  return (
    <div className={cn("grid content-start gap-2", className)}>
      <Label htmlFor={`${ids}-add`}>{label ?? t("calendar.reminders.label")}</Label>
      {list.length > 0 ? (
        <ul className="flex flex-wrap gap-2" aria-label={label ?? t("calendar.reminders.label")}>
          {list.map((m) => {
            const text = reminderLabel(t, m);
            return (
              <li
                key={m}
                data-testid="reminder"
                className="flex h-(--control-sm) items-center gap-1.5 rounded-full bg-muted pr-1 pl-3 text-sm"
              >
                <Bell className="size-3.5 text-muted-foreground" aria-hidden />
                {text}
                <Button
                  type="button"
                  variant="destructive-ghost"
                  size="icon"
                  data-compact
                  className="size-(--control-xs) rounded-full"
                  disabled={disabled}
                  aria-label={t("calendar.reminders.remove", { label: text })}
                  onClick={() => onChange(list.filter((x) => x !== m))}
                >
                  <X className="size-3.5" />
                </Button>
              </li>
            );
          })}
        </ul>
      ) : (
        <p className="text-sm text-muted-foreground">{t("calendar.reminders.none")}</p>
      )}
      {!full && !disabled && (
        <Select
          value=""
          onValueChange={(v) => {
            if (v === "custom") setCustom(true);
            else add(Number(v));
          }}
        >
          <SelectTrigger id={`${ids}-add`} className="w-full">
            <SelectValue placeholder={t("calendar.reminders.add")} />
          </SelectTrigger>
          <SelectContent>
            {presets.map((m) => (
              <SelectItem key={m} value={String(m)}>
                {reminderLabel(t, m)}
              </SelectItem>
            ))}
            <SelectItem value="custom">{t("calendar.reminders.custom")}</SelectItem>
          </SelectContent>
        </Select>
      )}
      {custom && !full && !disabled && (
        <div className="flex items-end gap-2">
          <div className="grid w-24 gap-1">
            <Label htmlFor={`${ids}-count`} className="text-xs text-muted-foreground">
              {t("calendar.reminders.count")}
            </Label>
            <Input
              id={`${ids}-count`}
              type="number"
              inputMode="numeric"
              min={1}
              value={count}
              onChange={(e) => setCount(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          <div className="grid flex-1 gap-1">
            <Label htmlFor={`${ids}-unit`} className="text-xs text-muted-foreground">
              {t("calendar.reminders.unit")}
            </Label>
            <Select value={unit} onValueChange={(v) => setUnit(v as ReminderUnit)}>
              <SelectTrigger id={`${ids}-unit`} className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {(Object.keys(REMINDER_UNITS) as ReminderUnit[]).map((u) => (
                  <SelectItem key={u} value={u}>
                    {t(`calendar.reminders.units.${u}`)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <Button
            type="button"
            className="h-11 rounded-full px-5"
            disabled={!customOk}
            onClick={() => {
              add(customMinutes);
              setCustom(false);
            }}
          >
            {t("calendar.reminders.ok")}
          </Button>
        </div>
      )}
      {(hint || (custom && !customOk)) && (
        <p className="text-xs text-muted-foreground">{hint ?? t("calendar.reminders.max")}</p>
      )}
    </div>
  );
}
