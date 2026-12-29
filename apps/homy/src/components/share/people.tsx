import {
  type Space,
  useMe,
  useMembers,
  useShareItem,
  useSpaceByWord,
  useSpaceFor,
  useSpaceOf,
} from "@homy/core";
import { cn } from "cn";
import { UserRound, UsersRound } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { SpaceIcon } from "@/components/space-look";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Legend } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";
import type { Shareable } from "./store";

type Audience = "mine" | "family" | "some";

/** In Homy: pick who sees an item: only me, everyone, or some people. */
export function PeoplePanel({
  name,
  item,
  onClose,
}: {
  name: string;
  item: NonNullable<Shareable["people"]>;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = (useMembers().data ?? []).filter((m) => m.user_id !== me);
  const { ownership, space } = useSpaceOf()(item.spaceId);
  const byWord = useSpaceByWord();
  const spaceFor = useSpaceFor();
  const share = useShareItem();
  const [audience, setAudience] = useState<Audience>(
    ownership === "family" ? "family" : ownership === "shared" ? "some" : "mine",
  );
  const [picked, setPicked] = useState<string[]>(
    ownership === "shared" && space
      ? space.members.map((m) => m.user_id).filter((id) => id !== me)
      : [],
  );
  const busy = spaceFor.isPending || share.isPending;
  const names = members.filter((m) => picked.includes(m.user_id)).map((m) => m.name.split(" ")[0]);

  const submit = async () => {
    try {
      let target: Space = audience;
      if (audience === "some") {
        if (picked.length === 0) return;
        target = (await spaceFor.mutateAsync(picked)).id;
      }
      const r = await share.mutateAsync({ kind: item.kind, id: item.id, space: target });
      const waiting = audience !== "mine" && r.space_id === item.spaceId && ownership === "mine";
      toast.success(
        waiting
          ? t("spaces.shareWaiting")
          : t("spaces.shareDone", {
              who:
                audience === "mine"
                  ? t("spaces.you")
                  : audience === "family"
                    ? t("spaces.everyone")
                    : names.join(", "),
            }),
      );
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  const options: { key: Audience; hint: string }[] = [
    { key: "mine", hint: t("spaces.onlyMeHint") },
    { key: "family", hint: t("spaces.everyoneHint") },
    { key: "some", hint: t("spaces.someMembersHint") },
  ];
  const labels: Record<Audience, string> = {
    mine: t("spaces.onlyMe"),
    family: t("spaces.everyone"),
    some: t("spaces.someMembers"),
  };

  return (
    <form
      className="grid gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div className="grid gap-1">
        <h3 className="text-sm font-medium">{t("spaces.shareTitle", { name })}</h3>
        <p className="text-sm text-muted-foreground">{t("spaces.shareHint")}</p>
      </div>
      <fieldset className="grid gap-2">
        <legend className="sr-only">{t("spaces.share")}</legend>
        {options.map(({ key, hint }) => (
          <button
            key={key}
            type="button"
            aria-pressed={audience === key}
            onClick={() => setAudience(key)}
            className={cn(
              "flex items-center gap-3 rounded-2xl p-3 text-left ring-1 transition-colors",
              audience === key
                ? "bg-secondary ring-foreground"
                : "ring-border hover:bg-secondary/60",
            )}
          >
            {key === "some" ? (
              ownership === "shared" ? (
                <SpaceIcon space={space} className="size-4" />
              ) : (
                <UsersRound className="size-4 shrink-0 text-muted-foreground" aria-hidden />
              )
            ) : (
              <SpaceIcon space={byWord(key)} slot className="size-4" />
            )}
            <span className="grid">
              <span className="text-sm font-medium">{labels[key]}</span>
              <span className="text-xs text-muted-foreground">{hint}</span>
            </span>
          </button>
        ))}
      </fieldset>
      {audience === "some" && (
        <fieldset className="grid gap-1">
          <Legend>{t("spaces.members")}</Legend>
          {members.map((m) => {
            const id = `share-${m.user_id}`;
            return (
              <label
                key={m.user_id}
                htmlFor={id}
                className="flex min-h-11 cursor-pointer items-center gap-3 rounded-row px-2 hover:bg-secondary/60"
              >
                <Checkbox
                  id={id}
                  checked={picked.includes(m.user_id)}
                  onCheckedChange={(c) =>
                    setPicked((p) => (c ? [...p, m.user_id] : p.filter((x) => x !== m.user_id)))
                  }
                />
                <UserRound className="size-4 text-muted-foreground" aria-hidden />
                <span className="text-sm">{m.name}</span>
              </label>
            );
          })}
          {picked.length === 0 && (
            <p className="text-xs text-muted-foreground">{t("spaces.pickMembers")}</p>
          )}
        </fieldset>
      )}
      <div className="flex justify-end gap-2">
        <Button type="button" variant="outline" onClick={onClose}>
          {t("spaces.cancel")}
        </Button>
        <Button type="submit" disabled={busy || (audience === "some" && picked.length === 0)}>
          {t("spaces.save")}
        </Button>
      </div>
    </form>
  );
}
