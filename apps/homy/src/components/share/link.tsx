import {
  type FilesShareLink,
  type FilesUpdateShare,
  shareUrl,
  useAlbumReach,
  useFilesShareOps,
  useFilesShares,
} from "@homy/core";
import { Check, Link2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { errorMessage } from "@/lib/errors";
import { EmailPanel } from "./email";
import {
  LinkFields,
  LinkOption,
  LinkRow,
  linkFields,
  linkSettings,
  useCopyAddress,
  useLinkOrigin,
} from "./fields";
import type { LinkedItem } from "./store";

/** The item as the API names it. */
const refOf = (item: LinkedItem) =>
  "albumId" in item
    ? { album_id: item.albumId }
    : "documentId" in item
      ? { document_id: item.documentId }
      : "folderId" in item
        ? { folder_id: item.folderId }
        : { path: item.path };

/** The name a link was given, not the item's. */
const ownName = (l: FilesShareLink) => (l.name === l.item_name ? "" : l.name);

/**
 * Share a file, a folder, a document or an album by link: make a link (name, expiry, password, what
 * visitors may do), copy it, and change or stop the links it already has.
 */
export function LinkPanel({
  item,
  onEmail,
}: {
  item: LinkedItem;
  /** Send a link by email, when Homy can. */
  onEmail?: (id: string) => void;
}) {
  const { t } = useTranslation();
  const album = "albumId" in item ? item : null;
  const links = useFilesShares(refOf(item));
  const ops = useFilesShareOps();
  const copy = useCopyAddress();
  const origin = useLinkOrigin();
  const [made, setMade] = useState<string | null>(null);
  const [editing, setEditing] = useState<FilesShareLink | null>(null);
  const live = (links.data ?? []).filter((l) => l.status !== "revoked");

  const stop = async (l: FilesShareLink) => {
    try {
      await ops.revoke(l.id);
      if (editing?.id === l.id) setEditing(null);
      toast.success(t("shares.revoked"));
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  return (
    <>
      <p className="text-sm text-muted-foreground">
        {t(album ? "shares.albumHint" : "shares.hint")}
      </p>
      {album && <Reach albumId={album.albumId} />}
      <LinkForm
        // Another link is another form.
        key={editing?.id ?? `new-${made}`}
        item={item}
        link={editing}
        onCancel={() => setEditing(null)}
        onSave={async (settings) => {
          if (editing) {
            const link = await ops.update(editing.id, settings);
            setEditing(null);
            toast.success(t(link.status === "pending" ? "shares.pendingHint" : "shares.changed"));
            return;
          }
          const link = await ops.create({ ...refOf(item), ...settings });
          setMade(link.id);
          if (link.status === "active") await copy(shareUrl(link, origin));
        }}
      />

      {live.length > 0 && (
        <section aria-label={t("shares.existing")} className="grid gap-2">
          <h3 className="text-sm font-medium">{t("shares.existing")}</h3>
          <ul className="grid gap-2" data-testid="share-links">
            {live.map((l) => (
              <LinkRow
                key={l.id}
                link={l}
                address={shareUrl(l, origin)}
                made={made === l.id}
                about={[
                  null,
                  l.allow_uploads && t("shares.takesPhotos"),
                  l.strip_location && t("shares.withoutLocation"),
                ]}
                onEmail={onEmail && (() => onEmail(l.id))}
                editing={editing?.id === l.id}
                onEdit={() => setEditing(editing?.id === l.id ? null : l)}
                onStop={() => void stop(l)}
              />
            ))}
          </ul>
          {live.some((l) => l.status === "pending") && (
            <p className="text-xs text-muted-foreground">{t("shares.pendingHint")}</p>
          )}
          {live.some((l) => !l.url) && (
            <p className="text-xs text-muted-foreground">{t("shares.localHint")}</p>
          )}
        </section>
      )}
    </>
  );
}

/** What a link opens, as its form needs it: where it is may be out of the member's sight. */
const itemOf = (l: FilesShareLink): LinkedItem => {
  const item = { name: l.item_name, editable: l.editable };
  if (l.album_id) return { ...item, albumId: l.album_id };
  if (l.document_id) return { ...item, documentId: l.document_id };
  if (l.folder_id) return { ...item, folderId: l.folder_id };
  return { ...item, path: l.path ?? "", folder: l.folder };
};

/** Change one link, by itself. */
export function EditFileLink({ link, onDone }: { link: FilesShareLink; onDone: () => void }) {
  const { t } = useTranslation();
  const { update } = useFilesShareOps();
  return (
    <LinkForm
      item={itemOf(link)}
      link={link}
      onCancel={onDone}
      onSave={async (settings) => {
        const now = await update(link.id, settings);
        toast.success(t(now.status === "pending" ? "shares.pendingHint" : "shares.changed"));
        onDone();
      }}
    />
  );
}

/** The item's links by email, or a new one that only shows. */
export function LinkEmail({
  item,
  first,
  onSent,
}: {
  item: LinkedItem;
  first?: string;
  onSent: () => void;
}) {
  const links = useFilesShares(refOf(item));
  const { create } = useFilesShareOps();
  if (!links.data) return null;
  return (
    <EmailPanel
      kind="files"
      links={links.data}
      first={first}
      create={() => create(refOf(item))}
      onSent={onSent}
    />
  );
}

/** What a link to the album shows today. */
function Reach({ albumId }: { albumId: string }) {
  const { t } = useTranslation();
  const reach = useAlbumReach(albumId).data;
  if (!reach) return null;
  return (
    <p className="text-sm text-muted-foreground" data-testid="link-reach">
      {[
        t("shares.reachPhotos", { count: reach.photos }),
        reach.albums > 0 && t("shares.reachAlbums", { count: reach.albums }),
        reach.private > 0 && t("shares.reachPrivate", { count: reach.private }),
        t("shares.reachLater"),
      ]
        .filter(Boolean)
        .join(" ")}
    </p>
  );
}

/** The settings of a new link, or of `link`, whose address stays the same. */
function LinkForm({
  item,
  link,
  onSave,
  onCancel,
}: {
  item: LinkedItem;
  link: FilesShareLink | null;
  onSave: (settings: FilesUpdateShare) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const album = "albumId" in item;
  const folder = "folderId" in item || ("path" in item && !!item.folder);
  const [fields, setFields] = useState(() => linkFields(link, link ? ownName(link) : ""));
  const [download, setDownload] = useState(link?.allow_download ?? true);
  const [edit, setEdit] = useState(link?.allow_edit ?? false);
  const [uploads, setUploads] = useState(link?.allow_uploads ?? false);
  const [strip, setStrip] = useState(link?.strip_location ?? false);
  const [busy, setBusy] = useState(false);

  const save = async () => {
    setBusy(true);
    try {
      await onSave({
        ...linkSettings(fields),
        allow_download: download,
        ...(album && { strip_location: strip }),
        ...(item.editable && (album ? { allow_uploads: uploads } : { allow_edit: edit })),
      });
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      className="grid grid-cols-[minmax(0,1fr)] gap-4"
      aria-label={link ? t("shares.changeTitle") : t("shares.create")}
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <LinkFields value={fields} onChange={setFields} link={link} placeholder={item.name} />
      <LinkOption label={t("shares.allowDownload")} checked={download} onChange={setDownload} />
      {!album && item.editable && (
        <LinkOption
          label={t("shares.allowEdit")}
          hint={t(folder ? "shares.allowEditFolder" : "shares.allowEditFile")}
          checked={edit}
          onChange={setEdit}
        />
      )}
      {album && (
        <LinkOption
          label={t("shares.stripLocation")}
          hint={t("shares.stripLocationHint")}
          checked={strip}
          onChange={setStrip}
        />
      )}
      {album && item.editable && (
        <LinkOption
          label={t("shares.allowUploads")}
          hint={t("shares.allowUploadsHint")}
          checked={uploads}
          onChange={setUploads}
        />
      )}
      <div className="flex gap-2">
        {link && (
          <Button type="button" variant="outline" className="flex-1" onClick={onCancel}>
            {t("shares.cancel")}
          </Button>
        )}
        <Button type="submit" className="flex-1" disabled={busy}>
          {link ? <Check /> : <Link2 />}
          {link ? t("shares.save") : t("shares.create")}
        </Button>
      </div>
    </form>
  );
}
