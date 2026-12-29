import {
  filesRoot,
  type Space,
  useFilesOps,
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
import { useAudience, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Legend } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";
import type { SharedWith } from "./store";

type Audience = "mine" | "family" | "some";

/**
 * Put an item in a space (`folder`: that space's place in Files, or a folder of it, for what is in
 * Files). Answers where it is then: a child's item stays until a guardian agrees.
 */
export function useMoveItem() {
  const share = useShareItem();
  const files = useFilesOps();
  return async (
    item: SharedWith,
    space: Space,
    folder: string | undefined,
  ): Promise<{ spaceId?: string; path?: string }> => {
    if ("kind" in item)
      return {
        spaceId: (await share.mutateAsync({ kind: item.kind, id: item.id, space })).space_id,
      };
    if (!folder) throw new Error("no such space");
    const { done } = await files.transfer([item.path], folder, false, "keep_both");
    return { path: done[0]?.to ?? undefined };
  };
}

/** What a member who picks other people should know first. */
function useMoveNote() {
  const { t } = useTranslation();
  return (item: SharedWith) => {
    if (item.isDefault) return t("shares.defaultMoves");
    if (!("kind" in item)) return null;
    if (item.kind === "contact") return t("shares.contactMoves");
    if (item.kind === "event") return t("shares.eventMoves");
    return null;
  };
}

/** In Homy: who sees an item, to change it when the member may. */
export function PeoplePanel(props: { name: string; item: SharedWith; onClose: () => void }) {
  return props.item.fixed ? <WhoSees {...props} /> : <PickPeople {...props} />;
}

function WhoSees({ name, item }: { name: string; item: SharedWith }) {
  const { t } = useTranslation();
  const { space } = useSpaceOf()(item.spaceId);
  const nameOf = useSpaceName();
  const audience = useAudience();
  return (
    <div className="grid gap-4">
      <h3 className="text-sm font-medium">{t("spaces.shareTitle", { name })}</h3>
      {space && (
        <div className="flex items-center gap-3 rounded-2xl p-3 ring-1 ring-border">
          <SpaceIcon space={space} slot className="size-4" />
          <span className="grid">
            <span className="text-sm font-medium">{nameOf(space)}</span>
            <span className="text-xs text-muted-foreground">{audience(space)}</span>
          </span>
        </div>
      )}
      <p className="text-sm text-muted-foreground">{t("shares.fixedPeople")}</p>
    </div>
  );
}

/** Pick who sees an item: only me, everyone, or some people. */
function PickPeople({
  name,
  item,
  onClose,
}: {
  name: string;
  item: SharedWith;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = (useMembers().data ?? []).filter((m) => m.user_id !== me);
  const { ownership, space } = useSpaceOf()(item.spaceId);
  const byWord = useSpaceByWord();
  const spaceFor = useSpaceFor();
  const moveItem = useMoveItem();
  const [moving, setMoving] = useState(false);
  const note = useMoveNote()(item);
  const [audience, setAudience] = useState<Audience>(
    ownership === "family" ? "family" : ownership === "shared" ? "some" : "mine",
  );
  const [picked, setPicked] = useState<string[]>(
    ownership === "shared" && space
      ? space.members.map((m) => m.user_id).filter((id) => id !== me)
      : [],
  );
  const busy = spaceFor.isPending || moving;
  const names = members.filter((m) => picked.includes(m.user_id)).map((m) => m.name.split(" ")[0]);

  const submit = async () => {
    setMoving(true);
    try {
      let target: Space = audience;
      // A child's private file stays the child's, like every other item (the server does it).
      let folder =
        audience === "mine" && ownership === "other" ? space?.folder : byWord(audience)?.folder;
      if (audience === "some") {
        if (picked.length === 0) return;
        const theirs = await spaceFor.mutateAsync(picked);
        target = theirs.id;
        folder = theirs.folder;
      }
      // A file that is there already stays in its folder.
      const stays = !("kind" in item) && !!folder && folder === space?.folder;
      const now = stays ? {} : await moveItem(item, target, folder && filesRoot(folder));
      const waiting = audience !== "mine" && now.spaceId === item.spaceId && ownership === "mine";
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
    } finally {
      setMoving(false);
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
        {note && <p className="text-sm text-muted-foreground">{note}</p>}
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
