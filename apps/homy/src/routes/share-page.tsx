import {
  ApiError,
  formatBytes,
  type SharedFile,
  sharedUrl,
  useShareBase,
  useSharedContent,
  useSharedInfo,
  useSharedTree,
  useShareUnlock,
} from "@homy/core";
import { useParams } from "@tanstack/react-router";
import {
  ChevronRight,
  Download,
  FileArchive,
  FileText,
  Folder,
  Link2Off,
  Lock,
} from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { canPreview, FilePreview } from "@/components/file-preview";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { SharedAlbumView } from "./shared-album";

/** Previews load files up to this size. */
const PREVIEW_MAX = 50 * 1024 * 1024;

/**
 * What a share link shows to anyone holding it, without an account: a file with its preview, a
 * folder to browse or an album of photos, with downloads when the link allows them. A link with a password asks for
 * it first.
 */
export function SharePage() {
  const { t } = useTranslation();
  const { token } = useParams({ strict: false }) as { token: string };
  const key = `homy.share.${token}`;
  const [grant, setGrant] = useState<string | null>(() => sessionStorage.getItem(key));
  const info = useSharedInfo(token, grant);

  if (info.isPending) {
    return (
      <div className="grid min-h-dvh place-items-center p-4">
        <Skeleton className="h-64 w-full max-w-md rounded-3xl" />
      </div>
    );
  }
  if (info.isError || !info.data) {
    return (
      <AuthLayout title={t("share.goneTitle")} hint={t("share.gone")}>
        <div className="tile size-12" style={tileStyle("files")}>
          <Link2Off className="size-6" />
        </div>
      </AuthLayout>
    );
  }
  if (info.data.locked) {
    return (
      <Unlock
        token={token}
        name={info.data.name}
        onGrant={(g) => {
          sessionStorage.setItem(key, g);
          setGrant(g);
        }}
      />
    );
  }
  const data = info.data;
  return (
    <div
      className={cn(
        "mx-auto grid min-h-dvh grid-cols-[minmax(0,1fr)] content-start gap-6 p-4 sm:p-8",
        data.album ? "max-w-7xl" : "max-w-4xl",
      )}
    >
      <header className="flex flex-wrap items-center justify-between gap-4">
        <Logo />
        <p className="text-sm text-muted-foreground">{t("share.sharedWithYou")}</p>
      </header>
      {data.album ? (
        <SharedAlbumView token={token} grant={grant} info={data} />
      ) : data.folder ? (
        <SharedFolderView
          token={token}
          grant={grant}
          name={data.name}
          download={data.allow_download}
        />
      ) : data.file ? (
        <SharedFileView
          token={token}
          grant={grant}
          file={data.file}
          download={data.allow_download}
        />
      ) : null}
      {data.expires_at && (
        <p className="text-center text-xs text-muted-foreground">
          {t("share.expires", { date: new Date(data.expires_at).toLocaleDateString() })}
        </p>
      )}
    </div>
  );
}

function Unlock({
  token,
  name,
  onGrant,
}: {
  token: string;
  name: string;
  onGrant: (grant: string) => void;
}) {
  const { t } = useTranslation();
  const unlock = useShareUnlock(token);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  return (
    <AuthLayout title={name} hint={t("share.locked")}>
      <form
        className="grid gap-4"
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          setError(undefined);
          try {
            onGrant(await unlock(password));
          } catch (err) {
            setError(
              err instanceof ApiError && err.status === 401
                ? t("share.wrongPassword")
                : err instanceof ApiError && err.status === 429
                  ? t("share.tooManyTries")
                  : t("errors.generic"),
            );
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="grid gap-2">
          <Label htmlFor="share-pw">{t("share.password")}</Label>
          <Input
            id="share-pw"
            type="password"
            autoFocus
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <FieldError message={error} />
        <Button type="submit" className="h-11 rounded-full" disabled={busy || !password}>
          <Lock />
          {t("share.open")}
        </Button>
      </form>
    </AuthLayout>
  );
}

function SharedFileView({
  token,
  grant,
  file,
  download,
}: {
  token: string;
  grant: string | null;
  file: SharedFile;
  download: boolean;
}) {
  const { t, i18n } = useTranslation();
  const base = useShareBase();
  const previewable = canPreview(file.mime, file.name) && file.size <= PREVIEW_MAX;
  const blob = useSharedContent(token, previewable ? file.path : null, grant);
  return (
    <section className="panel grid gap-4 p-(--panel-pad)" aria-label={file.name}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <h1 className="truncate text-2xl font-light tracking-tight">{file.name}</h1>
          <p className="text-sm text-muted-foreground tabular-nums">
            {formatBytes(file.size, i18n.language)}
          </p>
        </div>
        {download && (
          <Button asChild>
            <a href={sharedUrl(base, token, "content", { path: file.path, grant, download: true })}>
              <Download />
              {t("share.download")}
            </a>
          </Button>
        )}
      </div>
      {previewable ? (
        <FilePreview blob={blob.data} mime={blob.data?.type || file.mime} name={file.name} />
      ) : (
        <p className="rounded-2xl bg-secondary p-6 text-center text-sm text-muted-foreground">
          {t("files.noPreview")}
        </p>
      )}
    </section>
  );
}

function SharedFolderView({
  token,
  grant,
  name,
  download,
}: {
  token: string;
  grant: string | null;
  name: string;
  download: boolean;
}) {
  const { t, i18n } = useTranslation();
  const base = useShareBase();
  const [path, setPath] = useState("");
  const [open, setOpen] = useState<SharedFile | null>(null);
  const tree = useSharedTree(token, path, grant);
  const parts = path ? path.split("/") : [];
  const size = (n: number) => formatBytes(n, i18n.language);
  if (open) {
    return (
      <div className="grid gap-3">
        <Button variant="ghost" className="justify-self-start" onClick={() => setOpen(null)}>
          {t("share.back", { name: parts.at(-1) ?? name })}
        </Button>
        <SharedFileView token={token} grant={grant} file={open} download={download} />
      </div>
    );
  }
  return (
    <section className="panel grid gap-3 p-(--panel-pad)" aria-label={name}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <nav aria-label={t("share.where")} className="flex min-w-0 flex-wrap items-center gap-1">
          {[name, ...parts].map((p, i) => (
            <span key={parts.slice(0, i).join("/") || "."} className="flex items-center gap-1">
              {i > 0 && <ChevronRight className="size-4 text-muted-foreground" aria-hidden />}
              <button
                type="button"
                onClick={() => setPath(parts.slice(0, i).join("/"))}
                className={cn(
                  "min-h-(--control-sm) rounded-md px-1.5 py-0.5 hover:bg-accent/70",
                  i === parts.length ? "text-2xl font-light tracking-tight" : "text-sm",
                )}
              >
                {p}
              </button>
            </span>
          ))}
        </nav>
        {download && (
          <Button asChild variant="outline">
            <a href={sharedUrl(base, token, "zip", { path, grant })}>
              <FileArchive />
              {t("share.downloadZip")}
            </a>
          </Button>
        )}
      </div>
      {tree.isPending ? (
        <Skeleton className="h-40 rounded-2xl" />
      ) : !tree.data || (tree.data.folders.length === 0 && tree.data.files.length === 0) ? (
        <p className="p-6 text-center text-sm text-muted-foreground">{t("files.emptyFolder")}</p>
      ) : (
        <ul className="grid" data-testid="shared-items">
          {tree.data.folders.map((f) => (
            <li key={f.path}>
              <button
                type="button"
                onClick={() => setPath(f.path)}
                className="flex w-full items-center gap-3 rounded-lg px-2 py-2 text-left text-sm hover:bg-accent/70"
              >
                <Folder className="size-9 shrink-0 p-1.5 text-primary/80" aria-hidden />
                <span className="min-w-0 flex-1 truncate">{f.name}</span>
                <span className="text-muted-foreground tabular-nums">
                  {t("share.files", { count: f.files })} · {size(f.bytes)}
                </span>
              </button>
            </li>
          ))}
          {tree.data.files.map((f) => (
            <li key={f.path} className="flex items-center gap-1">
              <button
                type="button"
                onClick={() => setOpen(f)}
                className="flex min-w-0 flex-1 items-center gap-3 rounded-lg px-2 py-2 text-left text-sm hover:bg-accent/70"
              >
                {f.has_thumb ? (
                  <img
                    src={sharedUrl(base, token, "thumbnail", { path: f.path, grant })}
                    alt=""
                    loading="lazy"
                    className="size-9 shrink-0 rounded-md bg-secondary object-cover"
                  />
                ) : (
                  <span
                    className="grid size-9 shrink-0 place-items-center rounded-md bg-secondary"
                    aria-hidden
                  >
                    <FileText className="size-5 text-muted-foreground" strokeWidth={1.5} />
                  </span>
                )}
                <span className="min-w-0 flex-1 truncate">{f.name}</span>
                <span className="text-muted-foreground tabular-nums">{size(f.size)}</span>
              </button>
              {download && (
                <Button asChild variant="ghost" size="icon">
                  <a
                    href={sharedUrl(base, token, "content", {
                      path: f.path,
                      grant,
                      download: true,
                    })}
                    aria-label={t("share.downloadName", { name: f.name })}
                  >
                    <Download />
                  </a>
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
