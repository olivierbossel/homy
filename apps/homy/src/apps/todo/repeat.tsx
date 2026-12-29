import { TODO_UNITS, type TodoRepeat } from "@homy/core";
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
import { Switch } from "@/components/ui/switch";
import { useDraft, useRepeatWords } from "./parts";

const NEVER = "never";

/** How often a task comes back: never, or every so many days, weeks, months or years. */
export function RepeatField({
  value,
  locked,
  onChange,
}: {
  value: TodoRepeat | null;
  locked: boolean;
  /** `back` puts the field back when it couldn't be saved. */
  onChange: (value: TodoRepeat | null, back?: () => void) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const words = useRepeatWords();
  const every = useDraft(String(value?.every ?? 1), (v) => {
    const n = Number(v);
    if (value && Number.isInteger(n) && n >= 1 && n <= 365)
      onChange({ ...value, every: n }, () => every.reset());
    else every.reset();
  });
  return (
    <div className="grid gap-4">
      <div className="grid grid-cols-2 gap-3">
        <div className="grid min-w-0 gap-2">
          <Label htmlFor={`${id}-unit`}>{t("todo.repeat")}</Label>
          <Select
            value={value?.unit ?? NEVER}
            disabled={locked}
            onValueChange={(unit) =>
              onChange(
                unit === NEVER
                  ? null
                  : {
                      from: value?.from ?? "due",
                      every: value?.every ?? 1,
                      unit: unit as TodoRepeat["unit"],
                    },
              )
            }
          >
            <SelectTrigger id={`${id}-unit`} className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={NEVER}>{t("todo.repeatNever")}</SelectItem>
              {TODO_UNITS.map((unit) => (
                <SelectItem key={unit} value={unit}>
                  {words({ unit, every: value?.every ?? 1, from: "due" })}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        {value && (
          <div className="grid min-w-0 animate-in gap-2 fade-in motion-reduce:animate-none">
            <Label htmlFor={`${id}-every`}>
              {t("todo.repeatEvery")} ({t(`todo.repeatUnit.${value.unit}`)})
            </Label>
            <Input
              id={`${id}-every`}
              type="number"
              inputMode="numeric"
              min={1}
              max={365}
              value={every.value}
              onChange={(e) => every.set(e.target.value)}
              onBlur={every.flush}
              readOnly={locked}
              className="h-11 rounded-xl"
            />
          </div>
        )}
      </div>
      {value && (
        <div className="grid animate-in gap-2 fade-in motion-reduce:animate-none">
          <Label variant="choice">
            <Switch
              checked={value.from === "done"}
              disabled={locked}
              onCheckedChange={(done) => onChange({ ...value, from: done ? "done" : "due" })}
            />
            {t("todo.repeatFromDone")}
          </Label>
          <p className="text-sm text-muted-foreground">{t("todo.repeatHint")}</p>
        </div>
      )}
    </div>
  );
}
