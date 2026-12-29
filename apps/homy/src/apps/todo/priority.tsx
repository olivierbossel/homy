import { TODO_PRIORITIES, type TodoPriority, type TodoTask } from "@homy/core";
import { cn } from "cn";
import { Flag } from "lucide-react";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { ItemAction } from "@/components/item-menu";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

const NONE = "none";

const COLORS: Record<TodoPriority, string> = {
  low: "text-emerald-700 dark:text-emerald-300",
  medium: "text-warning-foreground",
  high: "text-destructive",
};

/** The flag in the color of a priority; only its outline when there is none. */
function PriorityFlag({ value }: { value: TodoPriority | null }) {
  return (
    <Flag
      className={cn("size-3.5", value ? cn("fill-current", COLORS[value]) : "opacity-60")}
      aria-hidden
    />
  );
}

/** The priority of a task among its details: its color, and always its name. */
export function PriorityMark({ value, done }: { value: TodoPriority; done: boolean }) {
  const { t } = useTranslation();
  return (
    <span className={cn("inline-flex items-center gap-1", !done && COLORS[value])}>
      <Flag className="size-3.5 fill-current" aria-hidden />
      <span className="sr-only">{t("todo.priority")} </span>
      <span>{t(`todo.priorities.${value}`)}</span>
    </span>
  );
}

export function PriorityField({
  value,
  locked,
  onChange,
}: {
  value: TodoPriority | null;
  locked: boolean;
  onChange: (v: TodoPriority | null) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="grid gap-2">
      <Label htmlFor={id}>{t("todo.priority")}</Label>
      <Select
        value={value ?? NONE}
        disabled={locked}
        onValueChange={(v) => onChange(v === NONE ? null : (v as TodoPriority))}
      >
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {[null, ...TODO_PRIORITIES].map((p) => (
            <SelectItem key={p ?? NONE} value={p ?? NONE}>
              <PriorityFlag value={p} />
              {t(`todo.priorities.${p ?? NONE}`)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

/** The same choice in the menu of a task. */
export function usePriorityAction(): (
  task: TodoTask,
  onChange: (v: TodoPriority | null) => void,
) => ItemAction {
  const { t } = useTranslation();
  return (task, onChange) => ({
    label: t("todo.priority"),
    icon: Flag,
    items: [null, ...TODO_PRIORITIES].map((p) => ({
      label: t(`todo.priorities.${p ?? NONE}`),
      mark: <PriorityFlag value={p} />,
      checked: (task.priority ?? null) === p,
      onSelect: () => onChange(p),
    })),
  });
}
