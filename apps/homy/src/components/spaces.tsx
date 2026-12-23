import {
  inSpace,
  SPACE_FILTERS,
  type Space,
  type SpaceFilter,
  type SpaceInfo,
  useCreateSpace,
  useMe,
  useMembers,
  useOwnership,
  useShareItem,
  useSpaceFor,
  useSpaceOf,
  useSpaces,
  useViewSpace,
} from "@homy/core";
import { cn } from "cn";
import { Clock, Lock, Plus, Share2, UserRound, Users, UsersRound } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import type { ItemAction } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { errorMessage } from "@/lib/errors";

/** The shared spaces the member is in. */
function useSharedSpaces(): SpaceInfo[] {
  return (useSpaces().data ?? []).filter((s) => s.kind === "shared");
}

/** A shared space's name, or its members' first names. */
export function spaceLabel(s: SpaceInfo): string {
  return s.name || s.members.map((m) => m.name.split(" ")[0]).join(", ");
}

/** All · Mine · Family, above a list. */
export function SpaceFilterTabs({
  value,
  onChange,
  className,
}: {
  value: SpaceFilter;
  onChange: (v: SpaceFilter) => void;
  className?: string;
}) {
  const { t } = useTranslation();
  const shared = useSharedSpaces();
  return (
    <Tabs value={value} onValueChange={(v) => onChange(v as SpaceFilter)} className={className}>
      <TabsList
        aria-label={t("spaces.show")}
        className="h-11 rounded-full bg-secondary p-1 ring-1 ring-border"
      >
        {SPACE_FILTERS.map((f) => (
          <TabsTrigger key={f} value={f}>
            {t(`spaces.${f}`)}
          </TabsTrigger>
        ))}
        {shared.map((sp) => (
          <TabsTrigger key={sp.id} value={sp.id} className="max-w-40">
            <span className="truncate">{spaceLabel(sp)}</span>
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}

/**
 * The space filter of a merged list (every item the member sees, each with its badge): the items
 * it shows, and the tabs to change it. The tabs only appear when the items are in more than one
 * space; otherwise there is nothing to filter.
 */
export function useSpaceFilter<T extends { space_id: string }>(
  items: T[],
  className?: string,
): { shown: T[]; tabs: ReactNode } {
  const [filter, setFilter] = useState<SpaceFilter>("all");
  const ownership = useOwnership();
  const mixed = new Set(items.map((i) => i.space_id)).size > 1;
  return {
    shown: inSpace(items, mixed ? filter : "all", ownership),
    tabs:
      mixed || filter !== "all" ? (
        <SpaceFilterTabs value={filter} onChange={setFilter} className={className} />
      ) : null,
  };
}

/** "Save to: Mine / Family" in create and upload forms, with who will see it. */
export function SpacePicker({
  value,
  onChange,
  className,
}: {
  value: Space;
  onChange: (v: Space) => void;
  className?: string;
}) {
  const { t } = useTranslation();
  const child = useMe().data?.policy?.profile === "child";
  const shared = useSharedSpaces().filter((sp) => sp.role === "edit");
  const picked = shared.find((sp) => sp.id === value);
  const hint = picked
    ? t("spaces.sharedWith", { names: picked.members.map((m) => m.name).join(", ") })
    : value === "family"
      ? t("spaces.familyHint")
      : t(child ? "spaces.mineChildHint" : "spaces.mineHint");
  return (
    <fieldset className={cn("grid gap-2", className)}>
      <legend className="mb-2 text-sm font-medium">{t("spaces.saveTo")}</legend>
      <div className="grid grid-cols-2 gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
        {(["family", "mine"] as const).map((s) => {
          const Icon = s === "family" ? Users : Lock;
          return (
            <button
              key={s}
              type="button"
              aria-pressed={value === s}
              onClick={() => onChange(s)}
              className={cn(
                "flex h-9 items-center justify-center gap-2 rounded-full text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-ring",
                value === s
                  ? "bg-foreground text-background"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Icon className="size-3.5" aria-hidden />
              {t(`spaces.${s}`)}
            </button>
          );
        })}
      </div>
      {shared.length > 0 && (
        <div className="flex flex-wrap gap-1">
          {shared.map((sp) => (
            <button
              key={sp.id}
              type="button"
              aria-pressed={value === sp.id}
              onClick={() => onChange(sp.id)}
              className={cn(
                "flex h-8 max-w-full items-center gap-1.5 rounded-full px-3 text-xs font-medium ring-1 ring-border transition-colors focus-visible:outline-2 focus-visible:outline-ring",
                value === sp.id
                  ? "bg-foreground text-background"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <UsersRound className="size-3.5 shrink-0" aria-hidden />
              <span className="truncate">{spaceLabel(sp)}</span>
            </button>
          ))}
        </div>
      )}
      <p className="text-xs text-muted-foreground">{hint}</p>
    </fieldset>
  );
}

/**
 * Who sees an item, when it isn't the whole Family: a lock on a private item (with the child's
 * name for a guardian), or the shared space's name. Renders nothing for Family items.
 */
export function PrivateMark({
  spaceId,
  className,
}: {
  spaceId: string | null | undefined;
  className?: string;
}) {
  const { t } = useTranslation();
  const { ownership, space } = useSpaceOf()(spaceId);
  const members = useMembers().data;
  if (ownership === "family") return null;
  if (ownership === "shared" && space) {
    const names = space.members.map((m) => m.name).join(", ");
    return (
      <Tooltip>
        <TooltipTrigger asChild>
          <span
            role="img"
            aria-label={t("spaces.sharedWith", { names })}
            className={cn(
              "inline-flex min-w-0 shrink items-center gap-1 text-muted-foreground",
              className,
            )}
          >
            <UsersRound className="size-3.5 shrink-0" aria-hidden />
            <span className="truncate text-xs">{spaceLabel(space)}</span>
          </span>
        </TooltipTrigger>
        <TooltipContent>{t("spaces.sharedWith", { names })}</TooltipContent>
      </Tooltip>
    );
  }
  const owner = space?.owner_user_id;
  const name = ownership === "other" ? members?.find((m) => m.user_id === owner)?.name : undefined;
  const label = name ? t("spaces.privateOf", { name }) : t("spaces.private");
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label={label}
          className={cn("inline-flex shrink-0 items-center gap-1 text-muted-foreground", className)}
        >
          <Lock className="size-3.5" aria-hidden />
          {name && <span className="text-xs">{name.split(" ")[0]}</span>}
        </span>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

/** Who will see what goes into a space, in one line. */
export function SpaceHint({ spaceId }: { spaceId: string | null | undefined }) {
  const { t } = useTranslation();
  const { ownership, space } = useSpaceOf()(spaceId);
  const child = useMe().data?.policy?.profile === "child";
  if (ownership === "shared" && space)
    return <>{t("spaces.sharedWith", { names: space.members.map((m) => m.name).join(", ") })}</>;
  if (ownership === "family") return <>{t("spaces.familyHint")}</>;
  return <>{t(child ? "spaces.mineChildHint" : "spaces.mineHint")}</>;
}

/** A child's upload waiting for a guardian to share it with the Family. */
export function AwaitingMark({
  className,
  label = false,
}: {
  className?: string;
  label?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label={t("spaces.awaiting")}
          className={cn("inline-flex shrink-0 items-center gap-1 text-muted-foreground", className)}
        >
          <Clock className="size-3.5" aria-hidden />
          {label && <span className="text-xs">{t("spaces.awaiting")}</span>}
        </span>
      </TooltipTrigger>
      <TooltipContent>{t("spaces.awaitingHint")}</TooltipContent>
    </Tooltip>
  );
}

/** What can be shared, as the server names it. */
export type ShareKind =
  | "document"
  | "folder"
  | "photo"
  | "album"
  | "shopping_list"
  | "calendar"
  | "address_book"
  | "account"
  | "goal"
  | "invoice"
  | "subscription"
  | "inbox_item";

type Audience = "mine" | "family" | "some";

/**
 * "Share…" on an item: an action for its menus and the dialog it opens. Pass the item's kind,
 * id, name and current space.
 */
export function useShareAction(): {
  action: (item: { kind: ShareKind; id: string; name: string; spaceId: string }) => ItemAction;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const [item, setItem] = useState<{
    kind: ShareKind;
    id: string;
    name: string;
    spaceId: string;
  } | null>(null);
  return {
    action: (it) => ({ label: t("spaces.share"), icon: Share2, onSelect: () => setItem(it) }),
    dialog: item && <ShareDialog key={item.id} item={item} onClose={() => setItem(null)} />,
  };
}

/** Pick who sees an item: only me, everyone, or some people. */
export function ShareDialog({
  item,
  onClose,
}: {
  item: { kind: ShareKind; id: string; name: string; spaceId: string };
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = (useMembers().data ?? []).filter((m) => m.user_id !== me);
  const { ownership, space } = useSpaceOf()(item.spaceId);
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

  const options: { key: Audience; icon: typeof Lock; hint: string }[] = [
    { key: "mine", icon: Lock, hint: t("spaces.onlyMeHint") },
    { key: "family", icon: Users, hint: t("spaces.everyoneHint") },
    { key: "some", icon: UsersRound, hint: t("spaces.someMembersHint") },
  ];
  const labels: Record<Audience, string> = {
    mine: t("spaces.onlyMe"),
    family: t("spaces.everyone"),
    some: t("spaces.someMembers"),
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("spaces.shareTitle", { name: item.name })}</DialogTitle>
            <DialogDescription>{t("spaces.shareHint")}</DialogDescription>
          </DialogHeader>
          <fieldset className="grid gap-2">
            <legend className="sr-only">{t("spaces.share")}</legend>
            {options.map(({ key, icon: Icon, hint }) => (
              <button
                key={key}
                type="button"
                aria-pressed={audience === key}
                onClick={() => setAudience(key)}
                className={cn(
                  "flex items-center gap-3 rounded-2xl p-3 text-left ring-1 transition-colors focus-visible:outline-2 focus-visible:outline-ring",
                  audience === key
                    ? "bg-secondary ring-foreground"
                    : "ring-border hover:bg-secondary/60",
                )}
              >
                <Icon className="size-4 shrink-0" aria-hidden />
                <span className="grid">
                  <span className="text-sm font-medium">{labels[key]}</span>
                  <span className="text-xs text-muted-foreground">{hint}</span>
                </span>
              </button>
            ))}
          </fieldset>
          {audience === "some" && (
            <fieldset className="grid gap-1">
              <legend className="mb-2 text-sm font-medium">{t("spaces.members")}</legend>
              {members.map((m) => {
                const id = `share-${m.user_id}`;
                return (
                  <label
                    key={m.user_id}
                    htmlFor={id}
                    className="flex min-h-11 cursor-pointer items-center gap-3 rounded-xl px-2 hover:bg-secondary/60"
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
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("spaces.cancel")}
            </Button>
            <Button type="submit" disabled={busy || (audience === "some" && picked.length === 0)}>
              {t("spaces.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

const NEW_SPACE = "__new";

/**
 * The space a scoped view shows (a budget, net worth, the month review): Family, Mine, each
 * shared space, and "New space…". The choice is shared by every scoped view.
 */
export function SpaceSelect({ className }: { className?: string }) {
  const { t } = useTranslation();
  const [space, setSpace] = useViewSpace();
  const shared = useSharedSpaces();
  const [creating, setCreating] = useState(false);
  return (
    <>
      <Select
        value={space}
        onValueChange={(v) => (v === NEW_SPACE ? setCreating(true) : setSpace(v))}
      >
        <SelectTrigger
          aria-label={t("spaces.view")}
          title={t("spaces.viewHint")}
          className={cn("h-11 min-w-36 max-w-60 rounded-full", className)}
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="family">
            <Users className="size-4" aria-hidden />
            {t("spaces.family")}
          </SelectItem>
          <SelectItem value="mine">
            <Lock className="size-4" aria-hidden />
            {t("spaces.mine")}
          </SelectItem>
          {shared.map((sp) => (
            <SelectItem key={sp.id} value={sp.id}>
              <UsersRound className="size-4" aria-hidden />
              <span className="truncate">{spaceLabel(sp)}</span>
            </SelectItem>
          ))}
          <SelectSeparator />
          <SelectItem value={NEW_SPACE}>
            <Plus className="size-4" aria-hidden />
            {t("spaces.newSpace")}
          </SelectItem>
        </SelectContent>
      </Select>
      {creating && (
        <CreateSpaceDialog onClose={() => setCreating(false)} onCreated={(sp) => setSpace(sp.id)} />
      )}
    </>
  );
}

/** Create a named space up front: a name, the people in it and what each may do. */
export function CreateSpaceDialog({
  onClose,
  onCreated,
}: {
  onClose: () => void;
  onCreated?: (space: SpaceInfo) => void;
}) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const members = (useMembers().data ?? []).filter((m) => m.user_id !== me);
  const create = useCreateSpace();
  const [name, setName] = useState("");
  const [roles, setRoles] = useState<Record<string, "edit" | "read">>({});
  const picked = Object.keys(roles);

  const submit = async () => {
    if (!name.trim() || picked.length === 0) return;
    try {
      const sp = await create.mutateAsync({
        name: name.trim(),
        members: picked.map((user_id) => ({ user_id, role: roles[user_id] ?? "edit" })),
      });
      toast.success(t("spaces.created"));
      onCreated?.(sp);
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("spaces.newSpaceTitle")}</DialogTitle>
            <DialogDescription>{t("spaces.newSpaceHint")}</DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="new-space-name">{t("spaces.name")}</Label>
            <Input
              id="new-space-name"
              value={name}
              maxLength={80}
              placeholder={t("spaces.newSpacePlaceholder")}
              onChange={(e) => setName(e.target.value)}
              autoFocus
            />
          </div>
          <fieldset className="grid gap-1">
            <legend className="mb-2 text-sm font-medium">{t("spaces.members")}</legend>
            {members.map((m) => {
              const id = `new-space-${m.user_id}`;
              const role = roles[m.user_id];
              return (
                <div
                  key={m.user_id}
                  className="flex min-h-11 items-center gap-3 rounded-xl px-2 hover:bg-secondary/60"
                >
                  <Checkbox
                    id={id}
                    checked={!!role}
                    onCheckedChange={(c) =>
                      setRoles((r) => {
                        const next = { ...r };
                        if (c) next[m.user_id] = "edit";
                        else delete next[m.user_id];
                        return next;
                      })
                    }
                  />
                  <label
                    htmlFor={id}
                    className="flex min-w-0 flex-1 cursor-pointer items-center gap-3"
                  >
                    <UserRound className="size-4 text-muted-foreground" aria-hidden />
                    <span className="truncate text-sm">{m.name}</span>
                  </label>
                  {role && (
                    <Select
                      value={role}
                      onValueChange={(v) =>
                        setRoles((r) => ({ ...r, [m.user_id]: v as "edit" | "read" }))
                      }
                    >
                      <SelectTrigger
                        aria-label={t("spaces.roleOf", { name: m.name })}
                        className="h-9 w-auto rounded-full text-xs"
                      >
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="edit">{t("spaces.canEdit")}</SelectItem>
                        <SelectItem value="read">{t("spaces.canRead")}</SelectItem>
                      </SelectContent>
                    </Select>
                  )}
                </div>
              );
            })}
            {picked.length === 0 && (
              <p className="text-xs text-muted-foreground">{t("spaces.pickMembers")}</p>
            )}
          </fieldset>
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={onClose}>
              {t("spaces.cancel")}
            </Button>
            <Button
              type="submit"
              disabled={!name.trim() || picked.length === 0 || create.isPending}
            >
              {t("spaces.newSpaceTitle")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
