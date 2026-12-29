import {
  filesRoot,
  parentFilesPath,
  type SharedInHomy,
  useSharedItems,
  useSpaceByWord,
  useSpaceOf,
  useSpaces,
} from "@homy/core";
import { Link, useNavigate } from "@tanstack/react-router";
import { Clock, ExternalLink, Loader2, Lock, UsersRound } from "lucide-react";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { type ItemKind, KINDS } from "@/components/share/kinds";
import { useMoveItem } from "@/components/share/people";
import { openShare, type Shareable, type SharedWith } from "@/components/share/store";
import { useAudience, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { useSeen } from "@/lib/seen";
import { ALL, Empty, Filters, KindFilter, Loading, type SharedFilters } from "./parts";

/** What the member added and others see, in Family and the shared spaces. */
export function SharedItems({ filters, search }: { filters: SharedFilters; search: string }) {
  const { t } = useTranslation();
  const { kind, space, set } = filters;
  const found = useSharedItems({ kind, space, q: search });
  const spaces = (useSpaces().data ?? []).filter((s) => s.kind !== "personal");
  const nameOf = useSpaceName();
  const items = found.data?.pages.flatMap((p) => p.items) ?? [];

  return (
    <>
      <Filters>
        <KindFilter
          value={kind}
          counts={found.data?.pages[0]?.counts ?? []}
          onChange={(k) => set({ kind: k })}
        />
        {spaces.length > 1 && (
          <Select
            value={space ?? ALL}
            onValueChange={(v) => set({ space: v === ALL ? undefined : v })}
          >
            <SelectTrigger aria-label={t("shared.space")} className="max-w-56 rounded-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={ALL}>{t("shared.allSpaces")}</SelectItem>
              {spaces.map((s) => (
                <SelectItem key={s.id} value={s.id}>
                  {nameOf(s)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )}
      </Filters>
      {found.isError ? (
        <Empty>{errorMessage(found.error, t)}</Empty>
      ) : found.isPending ? (
        <Loading />
      ) : items.length === 0 ? (
        <Empty>{t(search || kind || space ? "shared.nothing" : "shared.noItems")}</Empty>
      ) : (
        <ul className="grid gap-2" data-testid="shared-items" data-arrow-nav="rows">
          {items.map((i) => (
            <ItemRow key={`${i.kind}:${i.id}`} item={i} />
          ))}
        </ul>
      )}
      {found.hasNextPage && (
        <More
          key={found.data?.pages.length}
          busy={found.isFetchingNextPage}
          onMore={() => void found.fetchNextPage()}
        />
      )}
    </>
  );
}

/** The next page comes by itself when the end of the list does. */
function More({ busy, onMore }: { busy: boolean; onMore: () => void }) {
  const { t } = useTranslation();
  const [ref, seen] = useSeen<HTMLButtonElement>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each page
  useEffect(() => {
    if (seen) onMore();
  }, [seen]);
  return (
    <Button
      ref={ref}
      variant="outline"
      className="justify-self-center"
      disabled={busy}
      onClick={onMore}
    >
      {busy && <Loader2 className="animate-spin" />}
      {t("shared.more")}
    </Button>
  );
}

/** Who sees it, as the Share window changes it; nothing for a file whose place isn't known. */
function peopleOf(item: SharedInHomy): SharedWith | undefined {
  const at = { spaceId: item.space_id, fixed: !item.can_change, isDefault: item.is_default };
  const kind = item.kind as ItemKind;
  if (kind === "file" || kind === "files_folder")
    return item.path ? { path: item.path, ...at } : undefined;
  return { kind, id: item.id, ...at };
}

function ItemRow({ item }: { item: SharedInHomy }) {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();
  const { space } = useSpaceOf()(item.waiting_for ?? item.space_id);
  const nameOf = useSpaceName();
  const audience = useAudience();
  const makePrivate = useMakePrivate();
  const look = KINDS[item.kind as ItemKind];
  const people = peopleOf(item);
  const target = { to: look.to, search: (look.search?.(item) ?? {}) as never };
  const share: Shareable | undefined = people && {
    name: item.name,
    people,
    ...look.link?.(item),
  };
  const added = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium" }).format(
    new Date(item.created_at),
  );
  const canHide = !!people && item.can_change;
  const actions: ItemActions = [
    { label: t("shared.open"), icon: ExternalLink, onSelect: () => void navigate(target) },
    !!share && {
      label: t(item.can_change ? "shared.change" : "shared.who"),
      icon: UsersRound,
      share: true,
      onSelect: () => openShare(share),
    },
    canHide && {
      label: t("spaces.onlyMe"),
      icon: Lock,
      share: true,
      onSelect: () => void makePrivate(item, people),
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <li className="flex flex-wrap items-center gap-2 rounded-xl bg-secondary/60 px-4 py-3 text-sm">
        <Link
          {...target}
          className="flex min-h-(--control) min-w-0 flex-1 basis-48 items-center gap-3 rounded-lg"
        >
          <look.icon className="size-5 shrink-0 text-muted-foreground" aria-hidden />
          <span className="grid min-w-0 gap-0.5">
            <span className="truncate font-medium">{item.name}</span>
            <span className="text-xs text-muted-foreground">
              {item.waiting_for && (
                <>
                  <Clock className="mr-1 inline size-3.5 align-text-bottom" aria-hidden />
                  {t("spaces.awaiting")}
                  {" · "}
                </>
              )}
              {space && `${nameOf(space)} · ${audience(space)} · `}
              {t("shared.added", { date: added })}
            </span>
          </span>
        </Link>
        {/* On a phone, "…" is beside the name and has "Only me". */}
        {share && (
          <Button
            size="sm"
            variant="outline"
            className="max-sm:order-1"
            onClick={() => openShare(share)}
          >
            <UsersRound />
            {t(item.can_change ? "shared.change" : "shared.who")}
          </Button>
        )}
        {canHide && (
          <Button
            size="sm"
            variant="ghost"
            className="max-sm:hidden"
            onClick={() => void makePrivate(item, people)}
          >
            <Lock />
            {t("spaces.onlyMe")}
          </Button>
        )}
        <ItemMenuButton
          label={t("shares.more", { name: item.name })}
          className="size-(--control-sm)"
          actions={actions}
        />
      </li>
    </ItemMenu>
  );
}

/** Events and contacts change calendar or book on the way, so going back wouldn't restore them. */
const canUndo = (item: SharedInHomy) =>
  !item.waiting_for && !item.is_default && item.kind !== "event" && item.kind !== "contact";

/** Share an item no more: it goes back to the member's own space, and Undo returns it. */
function useMakePrivate() {
  const { t } = useTranslation();
  const move = useMoveItem();
  const mine = useSpaceByWord()("mine");

  return async (item: SharedInHomy, people: SharedWith) => {
    try {
      const now = await move(people, "mine", mine && filesRoot(mine.folder));
      const undo = async () => {
        try {
          const back =
            "kind" in people
              ? await move(people, item.space_id, undefined)
              : await move(
                  { ...people, path: now.path ?? "" },
                  item.space_id,
                  parentFilesPath(people.path),
                );
          // A child's item asks a guardian again.
          const waits = "kind" in people && back.spaceId !== item.space_id;
          toast.success(t(waits ? "spaces.shareWaiting" : "shared.undone"));
        } catch (e) {
          toast.error(errorMessage(e, t));
        }
      };
      const can = canUndo(item) && ("kind" in people || !!now.path);
      toast.success(
        t(item.waiting_for ? "shared.takenBack" : "spaces.shareDone", { who: t("spaces.you") }),
        can ? { action: { label: t("shared.undo"), onClick: () => void undo() } } : undefined,
      );
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };
}
