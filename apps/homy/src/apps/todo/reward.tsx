import {
  prizeDraft,
  type RewardPrize,
  readPrize,
  type TodoTask,
  useAppEnabled,
  useCurrentHousehold,
  useMe,
} from "@homy/core";
import { useState } from "react";
import { RewardField } from "@/components/prize";

/** What doing the task wins. Parents offer it to anyone, other adults on their own tasks. */
export function TaskReward({
  task,
  locked,
  onChange,
}: {
  task: TodoTask;
  locked: boolean;
  onChange: (reward: RewardPrize | null, back: () => void) => void;
}) {
  const on = useAppEnabled("rewards");
  const me = useMe().data;
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const now = prizeDraft(task.reward_minor, task.reward_prize, currency);
  const [draft, setDraft] = useState(now);
  const parent = me?.role === "owner" || me?.role === "admin";
  const own = me?.policy?.profile === "adult" && task.assignee_id === me.user.id;
  const may = !locked && (parent || own);
  if (!on || (!may && now.kind === "none")) return null;
  return (
    <RewardField
      value={may ? draft : now}
      currency={currency}
      locked={!may}
      onChange={setDraft}
      onDone={(v) => {
        const prize = readPrize(v, currency);
        // Not complete yet, or as it was.
        if (prize === undefined || (v.kind === now.kind && v.text === now.text)) return;
        onChange(prize, () => setDraft(now));
      }}
    />
  );
}
