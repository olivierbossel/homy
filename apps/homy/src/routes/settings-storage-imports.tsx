import {
  formatBytes,
  formatDate,
  type StorageImport,
  type StorageLocation,
  useCreateStorageImport,
  useDeleteStorageImport,
  useEnabledApps,
  useMembers,
  useScanStorageImport,
  useStorageFolders,
  useStorageImports,
  useUpdateStorageImport,
} from "@homy/core";
import {
  AlertTriangle,
  FileText,
  Image as ImageIcon,
  Loader2,
  Plus,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { FolderField } from "@/components/folder-picker";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

const FAMILY = "family";

/** Settings → Storage → Imported folders: files already on a storage, indexed where they are. */
export function StorageImports({ locations }: { locations: StorageLocation[] }) {
  const { t } = useTranslation();
  const imports = useStorageImports();
  const [adding, setAdding] = useState(false);
  return (
    <Section title={t("storage.importsTitle")} hint={t("storage.importsHint")}>
      <div className="grid gap-3">
        {imports.data?.length === 0 && (
          <p className="text-sm text-muted-foreground">{t("storage.importsNone")}</p>
        )}
        {imports.data?.map((i) => (
          <ImportCard key={i.id} item={i} />
        ))}
        <div>
          <Button variant="outline" className="mt-2 rounded-full" onClick={() => setAdding(true)}>
            <Plus /> {t("storage.importAdd")}
          </Button>
        </div>
      </div>
      {adding && <ImportDialog locations={locations} onClose={() => setAdding(false)} />}
    </Section>
  );
}

function ImportCard({ item: i }: { item: StorageImport }) {
  const { t, i18n } = useTranslation();
  const scan = useScanStorageImport();
  const update = useUpdateStorageImport();
  const remove = useDeleteStorageImport();
  const [confirm, setConfirm] = useState(false);
  const busy = i.status === "queued" || i.status === "scanning";
  const down = i.status === "unreachable";
  const Icon = i.target === "photos" ? ImageIcon : FileText;
  const toggleId = `import-delete-${i.id}`;
  return (
    <div className="grid gap-3 rounded-2xl p-4 ring-1 ring-border" data-testid="storage-import">
      <div className="flex flex-wrap items-start gap-4">
        <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-secondary">
          <Icon className="size-5" aria-hidden />
        </span>
        <div className="grid min-w-0 flex-1 gap-1">
          <div className="flex flex-wrap items-center gap-2">
            <span className="truncate font-medium">
              {i.location_name} › {i.path || "/"}
            </span>
            <Badge
              variant={down ? "destructive" : "secondary"}
              className="rounded-full"
              data-testid="import-status"
            >
              {busy && <Loader2 className="animate-spin" aria-hidden />}
              {down && <AlertTriangle aria-hidden />}
              {t(
                `storage.importStatus_${i.status as "queued" | "scanning" | "ok" | "unreachable"}`,
              )}
            </Badge>
          </div>
          <p className="text-sm text-muted-foreground">
            {t(i.target === "photos" ? "storage.importToPhotos" : "storage.importToDocuments", {
              space: i.owner_name ?? t("spaces.family"),
            })}
          </p>
          <p className="text-sm text-muted-foreground tabular-nums">
            {t("storage.files", { count: i.files, size: formatBytes(i.bytes, i18n.language) })}
            {i.scanned_at &&
              ` · ${t("storage.scanned", {
                when: formatDate(i.scanned_at, i18n.language, {
                  day: "numeric",
                  month: "short",
                  hour: "2-digit",
                  minute: "2-digit",
                }),
              })}`}
          </p>
          {i.last_error && (
            <p className={down ? "text-sm text-destructive" : "text-sm text-muted-foreground"}>
              {i.last_error}
            </p>
          )}
        </div>
        <div className="flex gap-1">
          <Button
            variant="ghost"
            size="icon"
            title={t("storage.rescan")}
            aria-label={t("storage.rescan")}
            disabled={busy || scan.isPending}
            onClick={() =>
              scan.mutate(i.id, { onError: (err) => toast.error(errorMessage(err, t)) })
            }
          >
            <RefreshCw />
          </Button>
          <Button
            variant="destructive-ghost"
            size="icon"
            title={t("storage.importRemove")}
            aria-label={t("storage.importRemove")}
            onClick={() => setConfirm(true)}
          >
            <Trash2 />
          </Button>
        </div>
      </div>
      <div className="flex items-center justify-between gap-4 border-t pt-3">
        <Label variant="choice" htmlFor={toggleId} className="font-normal text-muted-foreground">
          {t("storage.importDeleteFiles")}
        </Label>
        <Switch
          id={toggleId}
          checked={i.delete_files}
          disabled={update.isPending}
          onCheckedChange={(v) =>
            update.mutate(
              { id: i.id, delete_files: v },
              { onError: (err) => toast.error(errorMessage(err, t)) },
            )
          }
        />
      </div>
      <Dialog open={confirm} onOpenChange={setConfirm}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("storage.importRemoveTitle")}</DialogTitle>
            <DialogDescription>
              {t("storage.importRemoveBody", { count: i.files, path: i.path || "/" })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setConfirm(false)}>
              {t("storage.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={remove.isPending}
              onClick={() =>
                remove.mutate(i.id, {
                  onSuccess: () => {
                    setConfirm(false);
                    toast.success(t("storage.importRemoved"));
                  },
                  onError: (err) => toast.error(errorMessage(err, t)),
                })
              }
            >
              {t("storage.importRemove")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function ImportDialog({
  locations,
  onClose,
}: {
  locations: StorageLocation[];
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const apps = useEnabledApps();
  const members = useMembers();
  const create = useCreateStorageImport();
  const targets = (["photos", "documents"] as const).filter((a) => apps.includes(a));
  const [location, setLocation] = useState(locations[0]?.id ?? "");
  const [path, setPath] = useState("");
  const folders = useStorageFolders(location);
  const [target, setTarget] = useState<"photos" | "documents">(targets[0] ?? "photos");
  const [space, setSpace] = useState(FAMILY);
  const [deleteFiles, setDeleteFiles] = useState(false);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    create.mutate(
      {
        locationId: location,
        path,
        target,
        owner_id: space === FAMILY ? null : space,
        delete_files: deleteFiles,
      },
      {
        onSuccess: () => {
          toast.success(t("storage.importStarted"));
          onClose();
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form onSubmit={submit} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>{t("storage.importAdd")}</DialogTitle>
            <DialogDescription>{t("storage.importDialogHint")}</DialogDescription>
          </DialogHeader>
          {locations.length === 0 || targets.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              {t(locations.length === 0 ? "storage.importNeedsStorage" : "storage.importNeedsApps")}
            </p>
          ) : (
            <>
              <div className="grid gap-2">
                <Label htmlFor="import-location">{t("storage.importStorage")}</Label>
                <Select
                  value={location}
                  onValueChange={(id) => {
                    setLocation(id);
                    // A path of the other storage.
                    setPath("");
                  }}
                >
                  <SelectTrigger id="import-location" className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {locations.map((l) => (
                      <SelectItem key={l.id} value={l.id}>
                        {l.name}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <div className="grid gap-2">
                <Label htmlFor="import-path">{t("storage.importPath")}</Label>
                <FolderField
                  id="import-path"
                  value={path}
                  onChange={setPath}
                  source={folders}
                  topName={locations.find((l) => l.id === location)?.name ?? ""}
                  homyFolderAllowed={false}
                  placeholder="photo/2019"
                />
                <p className="text-xs text-muted-foreground">{t("storage.importPathHint")}</p>
              </div>
              <div className="grid gap-2 sm:grid-cols-2">
                <div className="grid gap-2">
                  <Label htmlFor="import-target">{t("storage.importTarget")}</Label>
                  <Select
                    value={target}
                    onValueChange={(v) => setTarget(v as "photos" | "documents")}
                  >
                    <SelectTrigger id="import-target" className="w-full">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {targets.map((a) => (
                        <SelectItem key={a} value={a}>
                          {t(`nav.${a}`)}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="grid gap-2">
                  <Label htmlFor="import-space">{t("storage.importSpace")}</Label>
                  <Select value={space} onValueChange={setSpace}>
                    <SelectTrigger id="import-space" className="w-full">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value={FAMILY}>{t("spaces.family")}</SelectItem>
                      {members.data
                        ?.filter((m) => m.profile !== "guest")
                        .map((m) => (
                          <SelectItem key={m.user_id} value={m.user_id}>
                            {m.name}
                          </SelectItem>
                        ))}
                    </SelectContent>
                  </Select>
                </div>
              </div>
              <div className="flex items-center justify-between gap-4">
                <Label variant="choice" htmlFor="import-delete" className="font-normal">
                  {t("storage.importDeleteFiles")}
                </Label>
                <Switch id="import-delete" checked={deleteFiles} onCheckedChange={setDeleteFiles} />
              </div>
            </>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("storage.cancel")}
            </Button>
            <Button type="submit" disabled={create.isPending || !location || targets.length === 0}>
              {t("storage.importStart")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
