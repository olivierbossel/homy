import {
  type EachResult,
  filesRoot,
  runEach,
  type Space,
  type SpaceInfo,
  useFilesOps,
  useMe,
  useMembers,
  useShareItem,
  useSpaceByWord,
  useSpaceFor,
  useSpaceOf,
  useSpaces,
  useSpaceWord,
} from "@homy/core";
import { cn } from "cn";
import { Layers, UserRound, UsersRound } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { MemberPicture } from "@/components/person";
import { SpaceIcon } from "@/components/space-look";
import { useAudience, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Legend } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";
import type { SharedWith } from "./store";

type Audience = "mine" | "people" | "spaces";

const firstName = (name: string) => name.split(" ")[0] ?? name;

/** Homy made the space for the people someone picked: it has their names. */
const isForPeople = (s: SpaceInfo) =>
  !s.name ||
  s.name
    .split(/, | & /)
    .sort()
    .join() ===
    s.members
      .map((m) => firstName(m.name))
      .sort()
      .join();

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
  return props.item.fixed ? (
    <WhoSees {...props} />
  ) : (
    <PickPeople name={props.name} items={[props.item]} onClose={props.onClose} />
  );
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

/**
 * Pick who sees an item, or several at once: only me, some people, or those of some spaces.
 * Several have no `name`, and what became of them goes to `onMoved`, with what to say of it.
 */
export function PickPeople({
  name,
  items,
  onClose,
  onMoved,
}: {
  name?: string;
  items: SharedWith[];
  onClose: () => void;
  onMoved?: (result: EachResult<SharedWith, unknown>, said: string) => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = (useMembers().data ?? []).filter((m) => m.user_id !== me);
  const spaceOf = useSpaceOf();
  // It starts on who sees them now, when that is the same for all.
  const now = items.every((i) => i.spaceId === items[0]?.spaceId) ? items[0] : undefined;
  const seen = now && spaceOf(now.spaceId);
  const ownership = seen?.ownership;
  const space = seen?.space;
  const byWord = useSpaceByWord();
  const spaceFor = useSpaceFor();
  const moveItem = useMoveItem();
  const [moving, setMoving] = useState(false);
  const noteOf = useMoveNote();
  const notes = [...new Set(items.map(noteOf))].filter((n) => n !== null);
  const [audience, setAudience] = useState<Audience | null>(
    !now
      ? null
      : ownership === "family"
        ? "spaces"
        : ownership === "shared"
          ? space && isForPeople(space)
            ? "people"
            : "spaces"
          : "mine",
  );
  const [picked, setPicked] = useState<string[]>(
    ownership === "shared" && space
      ? space.members.map((m) => m.user_id).filter((id) => id !== me)
      : [],
  );
  const nameOf = useSpaceName();
  const audienceOf = useAudience();
  const wordOf = useSpaceWord();
  // Family first, then the others the member may put something in.
  const spaces = (useSpaces().data ?? [])
    .filter((s) => s.kind !== "personal" && (s.role === "edit" || s.id === space?.id))
    .sort((a, b) => Number(b.kind === "family") - Number(a.kind === "family"));
  const [ticked, setTicked] = useState<string[] | null>(
    space && space.kind !== "personal" ? [space.id] : null,
  );
  // With one space there is nothing to choose.
  const chosen = spaces.filter((s) => (ticked ? ticked.includes(s.id) : spaces.length === 1));
  // An item is in one space: for several, the one of everyone in them.
  const family = chosen.find((s) => s.kind === "family");
  const together = [
    ...new Map(chosen.flatMap((s) => s.members).map((m) => [m.user_id, m.name])).entries(),
  ].filter(([id]) => id !== me);
  const missing =
    !audience || (audience === "people" ? !picked.length : audience === "spaces" && !chosen.length);
  const busy = spaceFor.isPending || moving;
  const names = members.filter((m) => picked.includes(m.user_id)).map((m) => firstName(m.name));

  const submit = async () => {
    setMoving(true);
    try {
      if (missing) return;
      let target: Space = "mine";
      let folder = byWord("mine")?.folder;
      const one = family ?? (chosen.length === 1 ? chosen[0] : undefined);
      if (audience === "spaces" && one) {
        target = wordOf(one.id);
        folder = one.folder;
      } else if (audience !== "mine") {
        const theirs = await spaceFor.mutateAsync(
          audience === "people" ? picked : together.map(([id]) => id),
        );
        target = theirs.id;
        folder = theirs.folder;
      }
      // Each answers whether it waits for a guardian.
      const moved = await runEach(items, async (item) => {
        const from = spaceOf(item.spaceId);
        // A child's private file stays the child's, like every other item (the server does it).
        const to = audience === "mine" && from.ownership === "other" ? from.space?.folder : folder;
        // A file that is there already stays in its folder.
        const stays = !("kind" in item) && !!to && to === from.space?.folder;
        const at = stays ? {} : await moveItem(item, target, to && filesRoot(to));
        return audience !== "mine" && at.spaceId === item.spaceId && from.ownership === "mine";
      });
      const who =
        audience === "mine"
          ? t("spaces.you")
          : audience === "people"
            ? names.join(", ")
            : family
              ? t("spaces.everyone")
              : chosen.map(nameOf).join(", ");
      const waiting = moved.done.length > 0 && moved.done.every((d) => d.result);
      if (onMoved) {
        const count = moved.done.length;
        onMoved(
          moved,
          waiting ? t("shared.manyWaiting", { count }) : t("shared.manyChanged", { count, who }),
        );
      } else {
        if (moved.failed[0]) throw moved.failed[0].error;
        toast.success(waiting ? t("spaces.shareWaiting") : t("spaces.shareDone", { who }));
      }
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setMoving(false);
    }
  };

  const options: { key: Audience; hint: string }[] = [
    { key: "mine", hint: t("spaces.onlyMeHint") },
    { key: "people", hint: t("spaces.someMembersHint") },
    { key: "spaces", hint: t("spaces.someSpacesHint") },
  ];
  const labels: Record<Audience, string> = {
    mine: t("spaces.onlyMe"),
    people: t("spaces.someMembers"),
    spaces: t("spaces.someSpaces"),
  };

  return (
    <form
      className="grid gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      {(name || notes.length > 0) && (
        <div className="grid gap-1">
          {name && (
            <>
              <h3 className="text-sm font-medium">{t("spaces.shareTitle", { name })}</h3>
              <p className="text-sm text-muted-foreground">{t("spaces.shareHint")}</p>
            </>
          )}
          {notes.map((n) => (
            <p key={n} className="text-sm text-muted-foreground">
              {n}
            </p>
          ))}
        </div>
      )}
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
            {key === "people" ? (
              <UsersRound className="size-4 shrink-0 text-muted-foreground" aria-hidden />
            ) : key === "spaces" ? (
              <Layers className="size-4 shrink-0 text-muted-foreground" aria-hidden />
            ) : (
              <UserRound className="size-4 shrink-0 text-muted-foreground" aria-hidden />
            )}
            <span className="grid">
              <span className="text-sm font-medium">{labels[key]}</span>
              <span className="text-xs text-muted-foreground">{hint}</span>
            </span>
          </button>
        ))}
      </fieldset>
      {audience === "people" && (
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
                <MemberPicture userId={m.user_id} name={m.name} />
                <span className="text-sm">{m.name}</span>
              </label>
            );
          })}
          {picked.length === 0 && (
            <p className="text-xs text-muted-foreground">{t("spaces.pickMembers")}</p>
          )}
        </fieldset>
      )}
      {audience === "spaces" && (
        <fieldset className="grid gap-1">
          <Legend>{t("spaces.title")}</Legend>
          {spaces.map((s) => {
            const id = `share-${s.id}`;
            return (
              <div
                key={s.id}
                className="flex min-h-11 items-center gap-3 rounded-row px-2 hover:bg-secondary/60"
              >
                <Checkbox
                  id={id}
                  checked={chosen.includes(s)}
                  aria-describedby={`${id}-who`}
                  onCheckedChange={(c) =>
                    setTicked(
                      spaces
                        .filter((x) => (x.id === s.id ? c === true : chosen.includes(x)))
                        .map((x) => x.id),
                    )
                  }
                />
                <label
                  htmlFor={id}
                  className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 py-2"
                >
                  <SpaceIcon space={s} className="size-4" />
                  <span className="text-sm">{nameOf(s)}</span>
                </label>
                <span
                  id={`${id}-who`}
                  className="min-w-0 truncate text-right text-xs text-muted-foreground"
                >
                  {audienceOf(s)}
                </span>
              </div>
            );
          })}
          {chosen.length === 0 && (
            <p className="text-xs text-muted-foreground">{t("spaces.pickSpaces")}</p>
          )}
          {chosen.length > 1 && !family && (
            <p className="text-xs text-muted-foreground">
              {t("spaces.severalSpaces", {
                names: together.map(([, name]) => firstName(name)).join(", "),
              })}
            </p>
          )}
        </fieldset>
      )}
      <div className="flex justify-end gap-2">
        <Button type="button" variant="outline" onClick={onClose}>
          {t("spaces.cancel")}
        </Button>
        <Button type="submit" disabled={busy || missing}>
          {t("spaces.save")}
        </Button>
      </div>
    </form>
  );
}
