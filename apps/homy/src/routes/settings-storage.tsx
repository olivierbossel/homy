import {
  formatBytes,
  formatDate,
  type NewStorageLocation,
  STORAGE_TARGETS,
  type StorageKind,
  type StorageLocation,
  type StorageTarget,
  useCheckStorage,
  useCreateStorage,
  useCurrentHousehold,
  useDeleteStorage,
  useEmptyStorage,
  useExportStorageKey,
  useFormStorageFolders,
  useMoveStorageFiles,
  useServerFolders,
  useSetPrivateEncryption,
  useSetStorageRoutes,
  useStorage,
  useTestStorage,
  useUpdateStorage,
} from "@homy/core";
import { cn } from "cn";
import {
  AlertTriangle,
  Cloud,
  FolderTree,
  Globe,
  HardDrive,
  KeyRound,
  Loader2,
  Lock,
  Pencil,
  Plus,
  RefreshCw,
  Server,
  TerminalSquare,
  Trash2,
} from "lucide-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { FolderField } from "@/components/folder-picker";
import { ItemMenu } from "@/components/item-menu";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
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
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { StorageImports } from "./settings-storage-imports";
import { Section } from "./settings-ui";

const KIND_ICONS: Record<StorageKind, typeof Cloud> = {
  s3: Cloud,
  webdav: Globe,
  sftp: TerminalSquare,
  smb: HardDrive,
  folder: FolderTree,
};

const SERVER = "server";

/** Settings → Storage: the household owner's storages and where each kind of data goes. */
export function StorageSettings() {
  const { t } = useTranslation();
  const owner = useCurrentHousehold()?.role === "owner";
  const storage = useStorage(owner);
  const [editing, setEditing] = useState<StorageLocation | "new" | null>(null);
  const data = storage.data;
  if (!owner) {
    return (
      <Section title={t("storage.title")}>
        <p className="text-sm text-muted-foreground">{t("channels.askAdmin")}</p>
      </Section>
    );
  }
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <Section title={t("storage.title")} hint={t("storage.hint")}>
        {!data ? (
          <Loader2 className="size-5 animate-spin text-muted-foreground" />
        ) : (
          <div className="grid gap-3">
            {data.locations.length === 0 && (
              <p className="text-sm text-muted-foreground">{t("storage.none")}</p>
            )}
            {data.locations.map((l) => (
              <LocationCard key={l.id} location={l} onEdit={() => setEditing(l)} />
            ))}
            {data.allowed ? (
              <div>
                <Button
                  variant="outline"
                  className="mt-2 rounded-full"
                  onClick={() => setEditing("new")}
                >
                  <Plus /> {t("storage.add")}
                </Button>
              </div>
            ) : (
              <p className="text-sm text-muted-foreground">
                {data.reason ?? t("storage.notAllowed")}
              </p>
            )}
          </div>
        )}
      </Section>
      {data && <PrivateSpaces on={data.encrypt_private} />}
      {data && data.locations.length > 0 && (
        <Routes
          locations={data.locations}
          routes={data.routes}
          pending={data.moves.pending}
          failed={data.moves.failed}
        />
      )}
      {data && data.locations.length > 0 && <StorageImports locations={data.locations} />}
      {editing && data && (
        <LocationDialog
          location={editing === "new" ? null : editing}
          folderRoots={data.folder_roots}
          onClose={() => setEditing(null)}
        />
      )}
    </div>
  );
}

function describe(l: StorageLocation): string {
  const c = l.config as Record<string, string | number | undefined>;
  const where = (() => {
    switch (l.kind) {
      case "s3":
        return [c.endpoint, c.bucket].filter(Boolean).join(" · ");
      case "webdav":
        return String(c.url ?? "");
      case "sftp":
        return `${c.user}@${c.host}${c.port ? `:${c.port}` : ""}`;
      case "smb":
        return `\\\\${c.host}\\${c.share}`;
      default:
        return String(c.path ?? "");
    }
  })();
  return l.root ? `${where} › ${l.root}` : where;
}

function LocationCard({ location: l, onEdit }: { location: StorageLocation; onEdit: () => void }) {
  const { t, i18n } = useTranslation();
  const check = useCheckStorage();
  const remove = useDeleteStorage();
  const empty = useEmptyStorage();
  const [confirm, setConfirm] = useState(false);
  const Icon = KIND_ICONS[l.kind as StorageKind] ?? Server;
  const down = l.status === "unreachable";
  const recheck = () => check.mutate(l.id, { onError: (err) => toast.error(errorMessage(err, t)) });
  return (
    <>
      <ItemMenu
        actions={[
          { label: t("storage.check"), icon: RefreshCw, onSelect: recheck },
          { label: t("storage.edit"), icon: Pencil, onSelect: onEdit },
          {
            label: t("storage.remove"),
            icon: Trash2,
            destructive: true,
            separated: true,
            onSelect: () => setConfirm(true),
          },
        ]}
      >
        <div className="flex flex-wrap items-start gap-4 rounded-2xl p-4 ring-1 ring-border">
          <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-secondary">
            <Icon className="size-5" aria-hidden />
          </span>
          <div className="grid min-w-0 flex-1 gap-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-medium">{l.name}</span>
              <span className="text-sm text-muted-foreground">
                {t(`storage.kind_${l.kind as StorageKind}`)}
              </span>
              <Badge
                variant={down ? "destructive" : "secondary"}
                className="rounded-full"
                data-testid="storage-status"
              >
                {down && <AlertTriangle aria-hidden />}
                {t(down ? "storage.unreachable" : "storage.ok")}
              </Badge>
              {l.encrypted && (
                <Badge variant="outline" className="rounded-full">
                  <Lock aria-hidden /> {t("storage.encrypted")}
                </Badge>
              )}
            </div>
            <p className="truncate text-sm text-muted-foreground">{describe(l)}</p>
            <p className="text-sm text-muted-foreground">
              {t("storage.files", { count: l.files, size: formatBytes(l.bytes, i18n.language) })}
              {l.checked_at &&
                ` · ${t("storage.checked", {
                  when: formatDate(l.checked_at, i18n.language, {
                    day: "numeric",
                    month: "short",
                    hour: "2-digit",
                    minute: "2-digit",
                  }),
                })}`}
            </p>
            {down && l.last_error && <p className="text-sm text-destructive">{l.last_error}</p>}
          </div>
          <div className="flex gap-1">
            {l.encrypted && (
              <ExportKey
                locationId={l.id}
                name={l.name}
                trigger={(open) => (
                  <Button
                    variant="ghost"
                    size="icon"
                    className="rounded-full"
                    aria-label={t("storage.exportKey")}
                    title={t("storage.exportKey")}
                    onClick={open}
                  >
                    <KeyRound />
                  </Button>
                )}
              />
            )}
            <Button
              variant="ghost"
              size="icon"
              className="rounded-full"
              aria-label={t("storage.check")}
              title={t("storage.check")}
              disabled={check.isPending}
              onClick={recheck}
            >
              <RefreshCw className={cn(check.isPending && "animate-spin")} />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="rounded-full"
              aria-label={t("storage.edit")}
              title={t("storage.edit")}
              onClick={onEdit}
            >
              <Pencil />
            </Button>
            <Button
              variant="destructive-ghost"
              size="icon"
              className="rounded-full"
              aria-label={t("storage.remove")}
              title={t("storage.remove")}
              onClick={() => setConfirm(true)}
            >
              <Trash2 />
            </Button>
          </div>
        </div>
      </ItemMenu>
      <Dialog open={confirm} onOpenChange={setConfirm}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("storage.removeTitle", { name: l.name })}</DialogTitle>
            <DialogDescription>
              {l.files > 0 ? t("storage.emptyHint", { count: l.files }) : t("storage.removeHint")}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setConfirm(false)}>
              {t("storage.cancel")}
            </Button>
            {l.files > 0 ? (
              <Button
                disabled={empty.isPending}
                onClick={() =>
                  empty.mutate(l.id, {
                    onSuccess: () => {
                      setConfirm(false);
                      toast.success(t("storage.emptyStarted", { name: l.name }));
                    },
                    onError: (err) => toast.error(errorMessage(err, t)),
                  })
                }
              >
                {t("storage.emptyFirst")}
              </Button>
            ) : (
              <Button
                variant="destructive"
                disabled={remove.isPending}
                onClick={() =>
                  remove.mutate(l.id, {
                    onSuccess: () => {
                      setConfirm(false);
                      toast.success(t("storage.removed"));
                    },
                    onError: (err) => toast.error(errorMessage(err, t)),
                  })
                }
              >
                {t("storage.remove")}
              </Button>
            )}
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}

function Routes({
  locations,
  routes,
  pending,
  failed,
}: {
  locations: StorageLocation[];
  routes: { target: StorageTarget; location_id?: string | null }[];
  pending: number;
  failed: number;
}) {
  const { t } = useTranslation();
  const set = useSetStorageRoutes();
  const move = useMoveStorageFiles();
  const [changed, setChanged] = useState(false);
  const save = (target: StorageTarget, value: string) => {
    const location_id = value === SERVER ? null : value;
    set.mutate(
      { routes: [{ target, location_id }], move_existing: false },
      {
        onSuccess: () => {
          setChanged(true);
          const name = locations.find((l) => l.id === location_id)?.name ?? t("storage.homyServer");
          toast.success(t("storage.routeSaved", { name }));
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };
  return (
    <Section title={t("storage.routes")} hint={t("storage.routesHint")}>
      <div className="grid gap-4">
        {STORAGE_TARGETS.map((target) => {
          const current = routes.find((r) => r.target === target)?.location_id ?? SERVER;
          const id = `route-${target}`;
          return (
            <div key={target} className="grid gap-2 sm:grid-cols-[1fr_16rem] sm:items-center">
              <div className="grid gap-0.5">
                <Label htmlFor={id}>{t(`storage.target_${target}`)}</Label>
                {target === "thumbnails" && (
                  <p className="text-sm text-muted-foreground">
                    {t("storage.targetHint_thumbnails")}
                  </p>
                )}
              </div>
              <Select value={current} onValueChange={(v) => save(target, v)}>
                <SelectTrigger id={id} className="h-11 w-full rounded-xl">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={SERVER}>
                    {target === "thumbnails"
                      ? t("storage.homyServerFast")
                      : t("storage.homyServer")}
                  </SelectItem>
                  {locations.map((l) => (
                    <SelectItem key={l.id} value={l.id}>
                      {l.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          );
        })}
        {pending > 0 ? (
          <p role="status" className="flex items-center gap-2 text-sm">
            <Loader2 className="size-4 animate-spin" aria-hidden />
            {t("storage.moving", { count: pending })}
          </p>
        ) : (
          changed && (
            <div className="flex flex-wrap items-center gap-3 rounded-2xl bg-secondary p-4 text-sm">
              <span className="flex-1">{t("storage.moveExisting")}</span>
              <Button
                size="sm"
                className="rounded-full"
                disabled={move.isPending}
                onClick={() =>
                  move.mutate(undefined, {
                    onSuccess: () => setChanged(false),
                    onError: (err) => toast.error(errorMessage(err, t)),
                  })
                }
              >
                {t("storage.moveAction")}
              </Button>
            </div>
          )
        )}
        {failed > 0 && (
          <p className="flex items-center gap-2 text-sm text-destructive">
            <AlertTriangle className="size-4" aria-hidden />
            {t("storage.moveFailed", { count: failed })}
          </p>
        )}
      </div>
    </Section>
  );
}

type Fields = Record<string, string>;

/** What it takes to reach a storage, and so to look at its folders. */
const REQUIRED_FIELDS: Record<StorageKind, string[]> = {
  s3: ["bucket"],
  webdav: ["url"],
  sftp: ["host", "user"],
  smb: ["host", "share", "user"],
  folder: ["path"],
};

const SECRET_FIELDS = ["password", "secret_access_key", "private_key"];

function initialFields(l: StorageLocation | null): Fields {
  if (!l) return {};
  const out: Fields = {};
  for (const [k, v] of Object.entries(l.config as Record<string, unknown>)) {
    if (v != null) out[k] = String(v);
  }
  return out;
}

function toSettings(kind: StorageKind, f: Fields): NewStorageLocation["settings"] {
  const s = (k: string) => (f[k]?.trim() ? f[k].trim() : undefined);
  const port = f.port?.trim() ? Number(f.port) : undefined;
  switch (kind) {
    case "s3":
      return {
        kind,
        bucket: s("bucket") ?? "",
        region: s("region"),
        endpoint: s("endpoint"),
        access_key_id: s("access_key_id"),
        secret_access_key: f.secret_access_key || undefined,
      };
    case "webdav":
      return {
        kind,
        url: s("url") ?? "",
        username: s("username"),
        password: f.password || undefined,
      };
    case "sftp":
      return {
        kind,
        host: s("host") ?? "",
        port,
        user: s("user") ?? "",
        password: f.password || undefined,
        private_key: s("private_key"),
      };
    case "smb":
      return {
        kind,
        host: s("host") ?? "",
        port,
        share: s("share") ?? "",
        domain: s("domain"),
        user: s("user") ?? "",
        password: f.password || undefined,
      };
    default:
      return { kind: "folder", path: s("path") ?? "" };
  }
}

function LocationDialog({
  location,
  folderRoots,
  onClose,
}: {
  location: StorageLocation | null;
  folderRoots: string[];
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const kinds: StorageKind[] = ["smb", "webdav", "sftp", "s3"];
  if (folderRoots.length > 0) kinds.push("folder");
  const [kind, setKind] = useState<StorageKind>((location?.kind as StorageKind) ?? "smb");
  const [name, setName] = useState(location?.name ?? "");
  const [root, setRoot] = useState(location ? location.root || "/" : "Homy");
  const [encrypted, setEncrypted] = useState(location?.encrypted ?? false);
  const [fields, setFields] = useState<Fields>(() => initialFields(location));
  const create = useCreateStorage();
  const update = useUpdateStorage();
  const test = useTestStorage();
  const storageFolders = useFormStorageFolders(toSettings(kind, fields), location?.id);
  const serverFolders = useServerFolders();
  const saved = new Set(location?.secrets ?? []);
  const busy = create.isPending || update.isPending || test.isPending;

  const field = (
    key: string,
    label: string,
    opts: { type?: string; hint?: string; placeholder?: string } = {},
  ) => {
    const id = `storage-${key}`;
    const secret = SECRET_FIELDS.includes(key);
    return (
      <div className="grid gap-2" key={key}>
        <Label htmlFor={id}>{label}</Label>
        <Input
          id={id}
          type={opts.type ?? "text"}
          value={fields[key] ?? ""}
          autoComplete={secret ? "new-password" : "off"}
          placeholder={secret && saved.has(key) ? t("storage.keepSecret") : opts.placeholder}
          onChange={(e) => setFields((f) => ({ ...f, [key]: e.target.value }))}
          className="h-11 rounded-xl"
        />
        {opts.hint && <p className="text-xs text-muted-foreground">{opts.hint}</p>}
      </div>
    );
  };

  const body = (): NewStorageLocation => ({
    name: name.trim() || t(`storage.kind_${kind}`),
    root,
    encrypted,
    settings: toSettings(kind, fields),
  });

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const done = (l: StorageLocation) => {
      toast.success(t("storage.connected", { name: l.name }));
      onClose();
    };
    const onError = (err: unknown) => toast.error(errorMessage(err, t));
    if (location) {
      update.mutate(
        {
          id: location.id,
          ...body(),
          // Re-encrypting runs over every file: send it only when it changes.
          encrypted: encrypted === location.encrypted ? undefined : encrypted,
        },
        { onSuccess: done, onError },
      );
    } else {
      create.mutate(body(), { onSuccess: done, onError });
    }
  };

  const kindFields: Record<StorageKind, ReactNode> = {
    smb: (
      <>
        <div className="grid gap-4 sm:grid-cols-[1fr_6rem]">
          {field("host", t("storage.host"), { placeholder: "nas.local" })}
          {field("port", t("storage.port"), { placeholder: "445" })}
        </div>
        {field("share", t("storage.share"), { placeholder: "home" })}
        <div className="grid gap-4 sm:grid-cols-2">
          {field("user", t("storage.username"))}
          {field("password", t("storage.password"), { type: "password" })}
        </div>
        {field("domain", t("storage.domain"), { placeholder: "WORKGROUP" })}
      </>
    ),
    webdav: (
      <>
        {field("url", t("storage.url"), { placeholder: "https://nas.local:5006/" })}
        <div className="grid gap-4 sm:grid-cols-2">
          {field("username", t("storage.username"))}
          {field("password", t("storage.password"), { type: "password" })}
        </div>
      </>
    ),
    sftp: (
      <>
        <div className="grid gap-4 sm:grid-cols-[1fr_6rem]">
          {field("host", t("storage.host"), { placeholder: "nas.local" })}
          {field("port", t("storage.port"), { placeholder: "22" })}
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          {field("user", t("storage.username"))}
          {field("password", t("storage.password"), { type: "password" })}
        </div>
        <div className="grid gap-2">
          <Label htmlFor="storage-private_key">{t("storage.privateKey")}</Label>
          <Textarea
            id="storage-private_key"
            rows={3}
            value={fields.private_key ?? ""}
            placeholder={
              saved.has("private_key")
                ? t("storage.keepSecret")
                : "-----BEGIN OPENSSH PRIVATE KEY-----"
            }
            onChange={(e) => setFields((f) => ({ ...f, private_key: e.target.value }))}
            className="rounded-xl font-mono text-xs"
          />
          <p className="text-xs text-muted-foreground">{t("storage.privateKeyHint")}</p>
        </div>
      </>
    ),
    s3: (
      <>
        {field("endpoint", t("storage.endpoint"), {
          hint: t("storage.endpointHint"),
          placeholder: "https://s3.eu-central-003.backblazeb2.com",
        })}
        <div className="grid gap-4 sm:grid-cols-2">
          {field("bucket", t("storage.bucket"))}
          {field("region", t("storage.region"), { placeholder: "us-east-1" })}
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          {field("access_key_id", t("storage.accessKey"))}
          {field("secret_access_key", t("storage.secretKey"), { type: "password" })}
        </div>
      </>
    ),
    folder: (
      <div className="grid gap-2">
        <Label htmlFor="storage-path">{t("storage.path")}</Label>
        <FolderField
          id="storage-path"
          value={fields.path ?? ""}
          onChange={(path) => setFields((f) => ({ ...f, path }))}
          source={serverFolders}
          topName={t("folderPicker.server")}
          placeholder={folderRoots[0]}
          inputClassName="h-11 rounded-xl"
        />
        <p className="text-xs text-muted-foreground">{folderRoots.join(", ")}</p>
      </div>
    ),
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="xl">
        <DialogHeader>
          <DialogTitle>{location ? location.name : t("storage.add")}</DialogTitle>
          <DialogDescription>{t(`storage.kindHint_${kind}`)}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <form className="grid gap-4" onSubmit={submit}>
            {!location && (
              <fieldset className="flex flex-wrap gap-2">
                <legend className="sr-only">{t("storage.add")}</legend>
                {kinds.map((k) => {
                  const Icon = KIND_ICONS[k];
                  return (
                    <Button
                      key={k}
                      type="button"
                      variant={k === kind ? "default" : "outline"}
                      aria-pressed={k === kind}
                      className="rounded-full"
                      onClick={() => setKind(k)}
                    >
                      <Icon aria-hidden /> {t(`storage.kind_${k}`)}
                    </Button>
                  );
                })}
              </fieldset>
            )}
            <div className="grid gap-2">
              <Label htmlFor="storage-name">{t("storage.name")}</Label>
              <Input
                id="storage-name"
                value={name}
                placeholder={t("storage.namePlaceholder")}
                onChange={(e) => setName(e.target.value)}
                className="h-11 rounded-xl"
              />
            </div>
            {kindFields[kind]}
            <div className="grid gap-2">
              <Label htmlFor="storage-root">{t("storage.root")}</Label>
              <FolderField
                id="storage-root"
                value={root}
                onChange={(path) => setRoot(path || "/")}
                onType={setRoot}
                source={storageFolders}
                topName={name.trim() || t(`storage.kind_${kind}`)}
                disabled={(location?.files ?? 0) > 0}
                browseDisabled={REQUIRED_FIELDS[kind].some((k) => !fields[k]?.trim())}
                inputClassName="h-11 rounded-xl"
              />
              <p className="text-xs text-muted-foreground">{t("storage.rootHint")}</p>
            </div>
            <div className="flex items-start justify-between gap-4 rounded-2xl bg-secondary p-4">
              <div className="grid gap-1">
                <Label variant="choice" htmlFor="storage-encrypt">
                  {t("storage.encrypt")}
                </Label>
                <p className="text-xs text-muted-foreground">{t("storage.encryptHint")}</p>
              </div>
              <Switch id="storage-encrypt" checked={encrypted} onCheckedChange={setEncrypted} />
            </div>
            <DialogFooter className="gap-2">
              <Button
                type="button"
                variant="outline"
                disabled={busy || !!location}
                className={cn(location && "hidden")}
                onClick={() =>
                  test.mutate(body(), {
                    onSuccess: () => toast.success(t("storage.testOk")),
                    onError: (err) => toast.error(errorMessage(err, t)),
                  })
                }
              >
                {test.isPending && <Loader2 className="animate-spin" />}
                {t("storage.test")}
              </Button>
              <Button type="submit" disabled={busy}>
                {(create.isPending || update.isPending) && <Loader2 className="animate-spin" />}
                {location ? t("storage.save") : t("storage.connect")}
              </Button>
            </DialogFooter>
          </form>
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}

function PrivateSpaces({ on }: { on: boolean }) {
  const { t } = useTranslation();
  const set = useSetPrivateEncryption();
  return (
    <Section title={t("storage.privateTitle")} hint={t("storage.privateHint")}>
      <div className="grid gap-4">
        <div className="flex items-center justify-between gap-4">
          <Label variant="choice" htmlFor="encrypt-private">
            {t("storage.privateSwitch")}
          </Label>
          <Switch
            id="encrypt-private"
            checked={on}
            disabled={set.isPending}
            onCheckedChange={(v) =>
              set.mutate(v, {
                onSuccess: () => toast.success(t(v ? "storage.privateOn" : "storage.privateOff")),
                onError: (err) => toast.error(errorMessage(err, t)),
              })
            }
          />
        </div>
        {on && (
          <div className="flex flex-wrap items-center gap-3">
            <p className="flex-1 text-sm text-muted-foreground">{t("storage.lostKey")}</p>
            <ExportKey
              name={t("storage.privateKeyName")}
              trigger={(open) => (
                <Button variant="outline" size="sm" className="rounded-full" onClick={open}>
                  <KeyRound /> {t("storage.exportKey")}
                </Button>
              )}
            />
          </div>
        )}
      </div>
    </Section>
  );
}

/** Asks for the password again, then shows an age key and how to use it. */
function ExportKey({
  locationId,
  name,
  trigger,
}: {
  locationId?: string;
  name: string;
  trigger: (open: () => void) => ReactNode;
}) {
  const { t } = useTranslation();
  const exportKey = useExportStorageKey();
  const [open, setOpen] = useState(false);
  const [password, setPassword] = useState("");
  const key = exportKey.data?.key;
  const close = (o: boolean) => {
    setOpen(o);
    if (!o) {
      setPassword("");
      exportKey.reset();
    }
  };
  return (
    <>
      {trigger(() => setOpen(true))}
      <Dialog open={open} onOpenChange={close}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("storage.exportTitle", { name })}</DialogTitle>
            <DialogDescription>{t("storage.exportHint")}</DialogDescription>
          </DialogHeader>
          {key ? (
            <div className="grid gap-3">
              <Textarea
                readOnly
                aria-label={t("storage.exportKey")}
                value={key}
                rows={2}
                className="rounded-xl font-mono text-xs"
                onFocus={(e) => e.currentTarget.select()}
              />
              <p className="text-sm text-muted-foreground">{t("storage.exportUse")}</p>
            </div>
          ) : (
            <form
              className="grid gap-4"
              onSubmit={(e) => {
                e.preventDefault();
                exportKey.mutate(
                  { location_id: locationId ?? null, password },
                  { onError: (err) => toast.error(errorMessage(err, t)) },
                );
              }}
            >
              <div className="grid gap-2">
                <Label htmlFor="export-password">{t("storage.exportPassword")}</Label>
                <Input
                  id="export-password"
                  type="password"
                  autoComplete="current-password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  className="h-11 rounded-xl"
                />
              </div>
              <DialogFooter>
                <Button type="submit" disabled={!password || exportKey.isPending}>
                  {exportKey.isPending && <Loader2 className="animate-spin" />}
                  {t("storage.exportShow")}
                </Button>
              </DialogFooter>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}
