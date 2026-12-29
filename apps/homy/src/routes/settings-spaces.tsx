import {
  type FormerSpace,
  iconOf,
  type SpaceInfo,
  useAdoptFormerSpace,
  useCanStyleSpace,
  useDeleteSpace,
  useExportFormerSpace,
  useFormerSpaces,
  useMe,
  useMembers,
  usePurgeFormerSpace,
  useRemoveSpaceMember,
  useSetSpaceMember,
  useSpaces,
  useUpdateSpace,
} from "@homy/core";
import {
  LogOut,
  Palette,
  Pencil,
  Plus,
  Trash2,
  Upload,
  UserMinus,
  UserPlus,
  Users,
} from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  type ItemAction,
  type ItemActions,
  ItemMenu,
  ItemMenuButton,
} from "@/components/item-menu";
import { MemberPicture } from "@/components/person";
import { IconPicker, SpaceBadge } from "@/components/space-look";
import { CreateSpaceDialog, spaceLabel, useAudience, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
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
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

/** Settings → You → Spaces: every space I use with its icon, and who is in the shared ones. */
export function SpacesSettings() {
  const { t } = useTranslation();
  const all = useSpaces().data ?? [];
  const shared = all.filter((s) => s.kind === "shared");
  const me = useMe().data?.user.id;
  // Family and my own space: only Family's icon can change.
  const basic = all.filter((s) => s.kind === "family" || s.owner_user_id === me);
  const [creating, setCreating] = useState(false);
  return (
    <Section title={t("spaces.title")} hint={t("spaces.settingsHint")}>
      <ul className="grid gap-3">
        {basic.map((s) => (
          <BasicSpace key={s.id} space={s} />
        ))}
        {shared.map((s) => (
          <SharedSpace key={s.id} space={s} />
        ))}
      </ul>
      {shared.length === 0 && (
        <p className="mt-3 text-sm text-muted-foreground">{t("spaces.none")}</p>
      )}
      <Button
        variant="outline"
        className="mt-3 justify-self-start"
        onClick={() => setCreating(true)}
      >
        <Plus aria-hidden />
        {t("spaces.newSpaceTitle")}
      </Button>
      {creating && <CreateSpaceDialog onClose={() => setCreating(false)} />}
    </Section>
  );
}

/** The icon of a space, as a button that changes it for those who choose it. */
function LookButton({
  space,
  name,
  onClick,
}: {
  space: SpaceInfo;
  name: string;
  onClick: () => void;
}) {
  const { t } = useTranslation();
  const canStyle = useCanStyleSpace()(space);
  if (!canStyle) return <SpaceBadge space={space} />;
  const label = t("spaces.changeLookOf", { name });
  return (
    <button
      type="button"
      aria-label={label}
      title={t("spaces.changeLook")}
      onClick={onClick}
      className="rounded-full transition hover:opacity-85"
    >
      <SpaceBadge space={space} />
    </button>
  );
}

/** Family or my own space: its icon, who sees it and what is in it. */
function BasicSpace({ space }: { space: SpaceInfo }) {
  const { t } = useTranslation();
  const name = useSpaceName()(space);
  const audience = useAudience()(space);
  const canStyle = useCanStyleSpace()(space);
  const [styling, setStyling] = useState(false);
  const actions: ItemActions = [
    canStyle && { label: t("spaces.changeLook"), icon: Palette, onSelect: () => setStyling(true) },
  ];
  return (
    <ItemMenu actions={actions}>
      <li className="flex items-center gap-3 rounded-2xl p-4 ring-1 ring-border">
        <LookButton space={space} name={name} onClick={() => setStyling(true)} />
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{name}</p>
          <p className="text-sm text-muted-foreground">
            {audience} · {t("spaces.items", { count: space.items })}
          </p>
        </div>
        {canStyle && <ItemMenuButton actions={actions} label={name} />}
        {styling && <LookDialog space={space} name={name} onClose={() => setStyling(false)} />}
      </li>
    </ItemMenu>
  );
}

/** Choose a space's icon. */
function LookDialog({
  space,
  name,
  onClose,
}: {
  space: SpaceInfo;
  name: string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const update = useUpdateSpace();
  const [icon, setIcon] = useState(iconOf(space));
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            update.mutate(
              { id: space.id, icon },
              {
                onSuccess: () => {
                  toast.success(t("spaces.lookSaved"));
                  onClose();
                },
                onError: (err) => toast.error(errorMessage(err, t)),
              },
            );
          }}
        >
          <DialogHeader>
            <DialogTitle className="flex items-center gap-3">
              <SpaceBadge icon={icon} />
              <span className="min-w-0 truncate">{name}</span>
            </DialogTitle>
            <DialogDescription>{t("spaces.lookHint")}</DialogDescription>
          </DialogHeader>
          <IconPicker value={icon} onChange={setIcon} />
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("spaces.cancel")}
            </Button>
            <Button type="submit" disabled={update.isPending}>
              {t("spaces.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function SharedSpace({ space }: { space: SpaceInfo }) {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const everyone = useMembers().data ?? [];
  const setMember = useSetSpaceMember();
  const removeMember = useRemoveSpaceMember();
  const del = useDeleteSpace();
  const [renaming, setRenaming] = useState(false);
  const [styling, setStyling] = useState(false);
  const editor = space.role === "edit";
  const label = spaceLabel(space);
  const outside = everyone.filter((m) => !space.members.some((x) => x.user_id === m.user_id));
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  const actions: ItemActions = [
    editor && { label: t("spaces.rename"), icon: Pencil, onSelect: () => setRenaming(true) },
    editor && { label: t("spaces.changeLook"), icon: Palette, onSelect: () => setStyling(true) },
    editor &&
      outside.length > 0 && {
        label: t("spaces.addMember"),
        icon: UserPlus,
        items: outside.map((m) => ({
          id: m.user_id,
          label: m.name,
          mark: <MemberPicture userId={m.user_id} name={m.name} />,
          onSelect: () =>
            setMember.mutate({ id: space.id, userId: m.user_id, role: "edit" }, { onError }),
        })),
      },
    !!me && {
      label: t("spaces.leave"),
      icon: LogOut,
      destructive: true,
      separated: true,
      onSelect: () =>
        removeMember.mutate(
          { id: space.id, userId: me },
          { onSuccess: () => toast.success(t("spaces.left")), onError },
        ),
    },
    editor && {
      label: t("spaces.delete"),
      icon: Trash2,
      destructive: true,
      disabled: space.items > 0,
      onSelect: () =>
        del.mutate(space.id, { onSuccess: () => toast.success(t("spaces.deleted")), onError }),
    },
  ];

  return (
    <ItemMenu actions={actions}>
      <li className="grid gap-3 rounded-2xl p-4 ring-1 ring-border">
        <div className="flex items-center gap-3">
          <LookButton space={space} name={label} onClick={() => setStyling(true)} />
          <div className="min-w-0 flex-1">
            <p className="truncate font-medium">{label}</p>
            <p className="text-sm text-muted-foreground">
              {t("spaces.items", { count: space.items })}
              {!editor && ` · ${t("spaces.readOnly")}`}
            </p>
          </div>
          <ItemMenuButton actions={actions} label={label} />
        </div>
        <ul aria-label={t("spaces.members")} className="grid gap-1">
          {space.members.map((m) => (
            <li key={m.user_id} className="flex min-h-11 items-center gap-3 px-1">
              <MemberPicture userId={m.user_id} name={m.name} />
              <span className="min-w-0 flex-1 truncate text-sm">
                {m.name}
                {m.user_id === me && ` (${t("spaces.you")})`}
              </span>
              {editor && m.user_id !== me ? (
                <>
                  <Select
                    value={m.role}
                    onValueChange={(role) =>
                      setMember.mutate(
                        { id: space.id, userId: m.user_id, role: role as "edit" | "read" },
                        { onError },
                      )
                    }
                  >
                    <SelectTrigger className="w-48" aria-label={m.name}>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="edit">{t("spaces.canEdit")}</SelectItem>
                      <SelectItem value="read">{t("spaces.canRead")}</SelectItem>
                    </SelectContent>
                  </Select>
                  <Button
                    variant="destructive-ghost"
                    size="icon"
                    aria-label={t("spaces.removeMember", { name: m.name })}
                    onClick={() =>
                      removeMember.mutate({ id: space.id, userId: m.user_id }, { onError })
                    }
                  >
                    <UserMinus />
                  </Button>
                </>
              ) : (
                <span className="text-xs text-muted-foreground">
                  {m.role === "edit" ? t("spaces.canEdit") : t("spaces.canRead")}
                </span>
              )}
            </li>
          ))}
        </ul>
        {editor && space.items > 0 && (
          <p className="text-xs text-muted-foreground">{t("spaces.deleteEmptyOnly")}</p>
        )}
        {styling && <LookDialog space={space} name={label} onClose={() => setStyling(false)} />}
        {renaming && <RenameDialog space={space} onClose={() => setRenaming(false)} />}
      </li>
    </ItemMenu>
  );
}

function RenameDialog({ space, onClose }: { space: SpaceInfo; onClose: () => void }) {
  const { t } = useTranslation();
  const rename = useUpdateSpace();
  const [name, setName] = useState(space.name ?? "");
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (!name.trim()) return;
            rename.mutate(
              { id: space.id, name: name.trim() },
              {
                onSuccess: () => {
                  toast.success(t("spaces.renamed"));
                  onClose();
                },
                onError: (err) => toast.error(errorMessage(err, t)),
              },
            );
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("spaces.rename")}</DialogTitle>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="space-name">{t("spaces.name")}</Label>
            <Input
              id="space-name"
              value={name}
              onChange={(e) => setName(e.target.value)}
              autoFocus
            />
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("spaces.cancel")}
            </Button>
            <Button type="submit" disabled={!name.trim() || rename.isPending}>
              {t("spaces.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** Household → Members, owner only: the private items of members who left. */
export function FormerSpaces() {
  const { t } = useTranslation();
  const owner = useMe().data?.role === "owner";
  const former = useFormerSpaces(owner).data ?? [];
  if (!owner || former.length === 0) return null;
  return (
    <Section title={t("spaces.formerTitle")} hint={t("spaces.formerHint")}>
      <ul className="divide-y divide-border">
        {former.map((f) => (
          <Former key={f.id} space={f} />
        ))}
      </ul>
    </Section>
  );
}

function Former({ space }: { space: FormerSpace }) {
  const { t } = useTranslation();
  const adopt = useAdoptFormerSpace();
  const purge = usePurgeFormerSpace();
  const exportSpace = useExportFormerSpace();
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const label = t("spaces.formerItems", { name: space.name, count: space.items });
  const actions: ItemAction[] = [
    {
      label: t("spaces.toFamily"),
      icon: Users,
      onSelect: () =>
        adopt.mutate(space.id, {
          onSuccess: () => toast.success(t("spaces.movedToFamily")),
          onError,
        }),
    },
    {
      label: t("spaces.exportFormer"),
      icon: Upload,
      onSelect: () =>
        exportSpace.mutate(space.id, {
          onSuccess: () => toast.success(t("spaces.exportFormerStarted", { name: space.name })),
          onError,
        }),
    },
    {
      label: t("spaces.purge"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () => {
        if (window.confirm(t("spaces.purgeConfirm", { name: space.name })))
          purge.mutate(space.id, { onSuccess: () => toast.success(t("spaces.purged")), onError });
      },
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <li className="flex items-center gap-3 py-3">
        <p className="min-w-0 flex-1 truncate">{label}</p>
        <Button
          variant="outline"
          size="sm"
          disabled={adopt.isPending}
          onClick={() => actions[0]?.onSelect?.()}
        >
          {t("spaces.toFamily")}
        </Button>
        <ItemMenuButton actions={actions} label={label} />
      </li>
    </ItemMenu>
  );
}
