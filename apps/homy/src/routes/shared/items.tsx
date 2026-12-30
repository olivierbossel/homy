import {
  filesRoot,
  parentFilesPath,
  runEach,
  type SharedInHomy,
  useSharedItems,
  useSpaceByWord,
  useSpaceOf,
  useSpaces,
} from "@homy/core";
import { Link, useNavigate } from "@tanstack/react-router";
import { Clock, ExternalLink, ListChecks, Loader2, Lock, UsersRound } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { type ItemKind, KINDS } from "@/components/share/kinds";
import { PickPeople, useMoveItem } from "@/components/share/people";
import { PickBox, type Picking, pickRow } from "@/components/share/picking";
import { openShare, type Shareable, type SharedWith } from "@/components/share/store";
import { useAudience, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { useSeen } from "@/lib/seen";
import { pickKeys, pickMode } from "@/lib/selecting";
import { ALL, Empty, Filters, KindFilter, Loading, type SharedFilters } from "./parts";
import {
  type PickedAction,
  PickedBar,
  SelectButton,
  type Selecting,
  usePicked,
  useReport,
} from "./selecting";

const keyOf = (i: SharedInHomy) => `${i.kind}:${i.id}`;

/** What the member added and others see, in Family and the shared spaces. */
export function SharedItems({
  filters,
  search,
  selecting,
}: {
  filters: SharedFilters;
  search: string;
  selecting: Selecting;
}) {
  const { t } = useTranslation();
  const { kind, space, set } = filters;
  const found = useSharedItems({ kind, space, q: search });
  const spaces = (useSpaces().data ?? []).filter((s) => s.kind !== "personal");
  const nameOf = useSpaceName();
  const items = found.data?.pages.flatMap((p) => p.items) ?? [];

  const order = items.filter(canMove).map(keyOf);
  const scope = JSON.stringify([kind, space, search]);
  const picked = usePicked(selecting, order, scope);
  const report = useReport();
  const takeBack = useTakeBack();
  const [busy, setBusy] = useState(false);
  const [changing, setChanging] = useState<Map<SharedWith, string> | null>(null);
  const chosen = items.filter((i) => picked.keys.has(keyOf(i)));

  // What is asked for now: a list that comes for older filters picks nothing.
  const wanted = useRef("");
  wanted.current = selecting.on ? scope : "";
  /** All of them, also those that didn't come yet. */
  const selectAll = async () => {
    setBusy(true);
    let all: Pick<typeof found, "data" | "hasNextPage" | "error" | "fetchNextPage"> = found;
    while (all.hasNextPage && !all.error && wanted.current === scope)
      all = await all.fetchNextPage();
    setBusy(false);
    if (wanted.current !== scope) return;
    if (all.error) toast.error(errorMessage(all.error, t));
    picked.pickAll((all.data?.pages ?? []).flatMap((p) => p.items.filter(canMove).map(keyOf)));
  };
  const hideAll = async () => {
    setBusy(true);
    const result = await runEach(chosen, takeBack);
    setBusy(false);
    const backs = result.done.flatMap((d) => d.result ?? []);
    const lost = result.done.length - backs.length;
    const undo = async () => {
      const undone = await runEach(backs, (back) => back());
      const count = undone.done.length;
      const waits = undone.done.some((d) => d.result);
      report(undone, t(waits ? "shared.manyWaiting" : "shared.manyUndone", { count }));
    };
    report(result, t("shared.manyHidden", { count: result.done.length }), {
      note: backs.length && lost ? t("shared.noUndo", { count: lost }) : undefined,
      undo: backs.length ? () => void undo() : undefined,
    });
    picked.settle(result.failed.map((f) => keyOf(f.row)));
  };
  const actions: PickedAction[] = !chosen.length
    ? []
    : [
        {
          label: t("shared.change"),
          short: t("shared.who"),
          icon: UsersRound,
          onSelect: () =>
            setChanging(
              new Map(
                chosen.flatMap((i) => {
                  const people = peopleOf(i);
                  return people ? [[people, keyOf(i)] as const] : [];
                }),
              ),
            ),
        },
        { label: t("spaces.onlyMe"), icon: Lock, onSelect: () => void hideAll() },
      ];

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
        <SelectButton selecting={selecting} disabled={!order.length} />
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
            <ItemRow
              key={keyOf(i)}
              item={i}
              picking={picked.of(keyOf(i))}
              pickedActions={actions}
            />
          ))}
        </ul>
      )}
      {found.hasNextPage && (
        <More
          key={found.data?.pages.length}
          busy={found.isFetchingNextPage}
          onMore={() => !busy && void found.fetchNextPage()}
        />
      )}
      <PickedBar
        selecting={selecting}
        count={picked.keys.size}
        busy={busy}
        actions={[
          { label: t("shared.selectAll"), icon: ListChecks, onSelect: () => void selectAll() },
          ...actions,
        ]}
      />
      {changing && (
        <Dialog open onOpenChange={(o) => !o && setChanging(null)}>
          <DialogContent size="md">
            <DialogHeader>
              <DialogTitle>{t("shared.changeTitle", { count: changing.size })}</DialogTitle>
              <DialogDescription>{t("shared.changeHint")}</DialogDescription>
            </DialogHeader>
            <PickPeople
              items={[...changing.keys()]}
              onClose={() => setChanging(null)}
              onMoved={(result, said) => {
                report(result, said);
                picked.settle(result.failed.flatMap((f) => changing.get(f.row) ?? []));
              }}
            />
          </DialogContent>
        </Dialog>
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

const PLACE = "flex min-h-(--control) min-w-0 flex-1 basis-48 items-center gap-3 rounded-lg";

/** Whether the member may change who sees it. */
const canMove = (item: SharedInHomy) => item.can_change && !!peopleOf(item);

function ItemRow({
  item,
  picking,
  pickedActions,
}: {
  item: SharedInHomy;
  picking: Picking;
  /** What its context menu offers once it is picked: what to do with all of them. */
  pickedActions: ItemActions;
}) {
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
  const canHide = canMove(item);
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
      onSelect: () => void makePrivate(item),
    },
  ];
  const what = (
    <>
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
    </>
  );
  return (
    <ItemMenu actions={picking.checked ? pickedActions : actions}>
      <li
        {...pickRow(
          picking,
          "flex flex-wrap items-center gap-2 rounded-xl bg-secondary/60 px-4 py-3 text-sm",
        )}
      >
        <PickBox picking={picking} name={item.name} />
        {picking.selecting ? (
          <span className={PLACE}>{what}</span>
        ) : (
          <Link
            {...target}
            className={PLACE}
            // The row picks it instead.
            onClick={(e) => !picking.disabled && pickMode(e, false) && e.preventDefault()}
            {...pickKeys((e) => {
              const how = pickMode(e, false);
              if (how && !picking.disabled) picking.pick(how);
            })}
          >
            {what}
          </Link>
        )}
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
            onClick={() => void makePrivate(item)}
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

/**
 * Share an item no more: it goes back to the member's own space. Answers how to return it, when that
 * can be done; returning says whether a guardian is asked again.
 */
function useTakeBack() {
  const move = useMoveItem();
  const mine = useSpaceByWord()("mine");

  return async (item: SharedInHomy): Promise<(() => Promise<boolean>) | undefined> => {
    const people = peopleOf(item);
    if (!people) throw new Error("no such place");
    const now = await move(people, "mine", mine && filesRoot(mine.folder));
    if (!canUndo(item)) return undefined;
    if ("kind" in people)
      return async () => (await move(people, item.space_id, undefined)).spaceId !== item.space_id;
    const { path } = now;
    if (!path) return undefined;
    return async () => {
      await move({ ...people, path }, item.space_id, parentFilesPath(people.path));
      return false;
    };
  };
}

/** The same for one item, with what to say of it and Undo. */
function useMakePrivate() {
  const { t } = useTranslation();
  const takeBack = useTakeBack();

  return async (item: SharedInHomy) => {
    try {
      const back = await takeBack(item);
      const undo = async () => {
        try {
          toast.success(t((await back?.()) ? "spaces.shareWaiting" : "shared.undone"));
        } catch (e) {
          toast.error(errorMessage(e, t));
        }
      };
      toast.success(
        t(item.waiting_for ? "shared.takenBack" : "spaces.shareDone", { who: t("spaces.you") }),
        back ? { action: { label: t("shared.undo"), onClick: () => void undo() } } : undefined,
      );
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };
}
