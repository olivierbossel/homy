import {
  type Document,
  type ScanMode,
  type ScanPage,
  type ScanPoint,
  type Space,
  scanCornersValid,
  scanModes,
  useAddScanPage,
  useDeleteScanPage,
  useDiscardScan,
  useFinishScan,
  useScan,
  useScanPageImage,
  useStartScan,
  useUpdateScanPage,
} from "@homy/core";
import {
  ArrowLeft,
  ArrowRight,
  Camera,
  Check,
  ImagePlus,
  Loader2,
  Maximize,
  RotateCw,
  Trash2,
  X,
} from "lucide-react";
import {
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useObjectUrl } from "@/components/file-preview";
import { SpaceSelect } from "@/components/spaces";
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
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

const CORNERS = ["topLeft", "topRight", "bottomRight", "bottomLeft"] as const;
const WHOLE: ScanPoint[] = [
  { x: 0, y: 0 },
  { x: 1, y: 0 },
  { x: 1, y: 1 },
  { x: 0, y: 1 },
];

/** Whether this device's main pointer is a finger: phones and tablets open on the camera. */
const touchFirst = () =>
  typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches;
const cameraSupported = () =>
  typeof navigator !== "undefined" && !!navigator.mediaDevices?.getUserMedia;

/**
 * Full-screen document scanner: photograph pages (camera, or photos from files), check each
 * page's outline, then save them as one PDF document.
 */
export function Scanner({
  open,
  onClose,
  folderId,
  space,
  onSaved,
}: {
  open: boolean;
  onClose: () => void;
  folderId?: string;
  /** The space offered first; the member may pick another before saving. */
  space: Space;
  onSaved: (doc: Document) => void;
}) {
  const { t } = useTranslation();
  const [scanId, setScanId] = useState<string | null>(null);
  const scan = useScan(scanId);
  const pages = scan.data?.pages ?? [];
  const start = useStartScan();
  const add = useAddScanPage();
  const finish = useFinishScan();
  const discard = useDiscardScan();
  const [adding, setAdding] = useState(0);
  const [editing, setEditing] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const [picked, setPicked] = useState<Space | null>(null);
  const target = picked ?? space;
  const [confirm, setConfirm] = useState(false);
  const [camera, setCamera] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);
  const starting = useRef<Promise<string> | null>(null);

  useEffect(() => {
    if (open) {
      setCamera(touchFirst() && cameraSupported());
      return;
    }
    setScanId(null);
    setEditing(null);
    setTitle("");
    setPicked(null);
    setConfirm(false);
    starting.current = null;
  }, [open]);

  /** The scan, started with the first page. */
  const session = () => {
    if (scanId) return Promise.resolve(scanId);
    starting.current ??= start.mutateAsync().then((s) => {
      setScanId(s.id);
      return s.id;
    });
    return starting.current;
  };

  const addPhotos = async (files: Blob[]) => {
    if (!files.length) return;
    setAdding((n) => n + files.length);
    try {
      const id = await session();
      for (const [i, file] of files.entries()) {
        try {
          await add.mutateAsync({
            scanId: id,
            file,
            filename: file instanceof File ? file.name : `page-${i + 1}.jpg`,
          });
        } catch (err) {
          toast.error(errorMessage(err, t));
        } finally {
          setAdding((n) => n - 1);
        }
      }
    } catch (err) {
      setAdding(0);
      toast.error(errorMessage(err, t));
    }
  };

  const close = () => {
    if (pages.length || adding) setConfirm(true);
    else {
      if (scanId) discard.mutate(scanId);
      onClose();
    }
  };

  const save = async () => {
    if (!scanId) return;
    try {
      const doc = await finish.mutateAsync({
        scanId,
        title: title.trim() || undefined,
        folder_id: folderId,
        space: target,
      });
      toast.success(t("docs.scan.saved"));
      onClose();
      onSaved(doc);
    } catch (err) {
      toast.error(errorMessage(err, t));
    }
  };

  const page = pages.find((p) => p.id === editing);

  return (
    <Dialog open={open} onOpenChange={(o) => !o && close()}>
      <DialogContent
        data-testid="scanner"
        showCloseButton={false}
        className="flex h-dvh max-h-dvh w-screen max-w-none flex-col gap-0 rounded-none border-0 bg-neutral-950 p-0 text-neutral-50 sm:max-w-none"
      >
        <header className="flex items-center gap-2 p-3 pt-[max(0.75rem,env(safe-area-inset-top))]">
          <Button
            variant="ghost"
            size="icon"
            className="rounded-full text-neutral-50 hover:bg-white/10 hover:text-neutral-50"
            aria-label={page ? t("docs.scan.allPages") : t("docs.cancel")}
            onClick={() => (page ? setEditing(null) : close())}
          >
            {page ? <ArrowLeft /> : <X />}
          </Button>
          <div className="min-w-0 flex-1">
            <DialogTitle className="truncate text-base font-medium">
              {page ? t("docs.scan.adjust", { n: page.ord + 1 }) : t("docs.scan.title")}
            </DialogTitle>
            <DialogDescription className="truncate text-xs text-neutral-400">
              {page ? t("docs.scan.adjustHint") : t("docs.scan.pages", { count: pages.length })}
            </DialogDescription>
          </div>
          {!page && (
            <Button
              className="h-(--control-sm) rounded-full px-4 bg-brand text-brand-foreground hover:bg-brand/90"
              disabled={!pages.length || adding > 0 || finish.isPending}
              onClick={() => void save()}
            >
              {finish.isPending ? <Loader2 className="animate-spin" /> : <Check />}
              {t("docs.scan.save")}
            </Button>
          )}
        </header>

        {page && scanId ? (
          <PageEditor
            key={page.id}
            scanId={scanId}
            page={page}
            count={pages.length}
            onDone={() => setEditing(null)}
          />
        ) : (
          <>
            <div className="relative min-h-0 flex-1">
              {camera ? (
                <CameraView
                  onShot={(blob) => void addPhotos([blob])}
                  onUnavailable={() => {
                    setCamera(false);
                    toast.info(t("docs.scan.cameraUnavailable"));
                  }}
                />
              ) : (
                <div className="grid h-full place-content-center justify-items-center gap-4 p-6 text-center">
                  <p className="max-w-sm text-sm text-pretty text-neutral-300">
                    {t("docs.scan.hint")}
                  </p>
                  <div className="flex flex-wrap justify-center gap-2">
                    <Button
                      className="h-11 rounded-full px-5 bg-brand text-brand-foreground hover:bg-brand/90"
                      onClick={() => fileRef.current?.click()}
                    >
                      <ImagePlus />
                      {t("docs.scan.choosePhotos")}
                    </Button>
                    {cameraSupported() && (
                      <Button
                        variant="ghost"
                        className="h-11 rounded-full bg-white/10 px-5 text-neutral-50 hover:bg-white/20 hover:text-neutral-50"
                        onClick={() => setCamera(true)}
                      >
                        <Camera />
                        {t("docs.scan.useCamera")}
                      </Button>
                    )}
                  </div>
                </div>
              )}
            </div>

            <footer className="grid gap-3 p-3 pb-[max(0.75rem,env(safe-area-inset-bottom))]">
              {(pages.length > 0 || adding > 0) && (
                <ol
                  className="flex gap-2 overflow-x-auto pb-1"
                  aria-label={t("docs.scan.pages", { count: pages.length })}
                >
                  {pages.map((p) => (
                    <li key={p.id} className="shrink-0">
                      <PageThumb scanId={scanId} page={p} onOpen={() => setEditing(p.id)} />
                    </li>
                  ))}
                  {Array.from({ length: adding }, (_, i) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: placeholders have no identity
                    <li key={i} className="shrink-0">
                      <div className="grid h-24 w-18 place-items-center rounded-lg bg-white/10">
                        <Loader2
                          className="size-4 animate-spin"
                          aria-label={t("docs.scan.reading")}
                        />
                      </div>
                    </li>
                  ))}
                </ol>
              )}
              {pages.length > 0 && (
                <div className="grid gap-3 sm:grid-cols-2">
                  <div className="grid content-start gap-1.5">
                    <Label htmlFor="scan-title" className="text-xs text-neutral-400">
                      {t("docs.scan.titleLabel")}
                    </Label>
                    <Input
                      id="scan-title"
                      value={title}
                      onChange={(e) => setTitle(e.target.value)}
                      className="h-(--control-sm) rounded-full border-white/15 bg-white/5 text-neutral-50"
                    />
                  </div>
                  <div className="grid min-w-0 content-start gap-1.5">
                    <Label htmlFor="scan-space" className="text-xs text-neutral-400">
                      {t("spaces.saveTo")}
                    </Label>
                    <SpaceSelect
                      id="scan-space"
                      value={target}
                      onChange={setPicked}
                      className="h-10! w-full rounded-full border-white/15 bg-white/5 text-neutral-50"
                    />
                  </div>
                </div>
              )}
              <input
                ref={fileRef}
                type="file"
                multiple
                accept="image/*"
                className="sr-only"
                tabIndex={-1}
                aria-label={t("docs.scan.choosePhotos")}
                data-testid="scan-files"
                onChange={(e) => {
                  void addPhotos(Array.from(e.target.files ?? []));
                  e.target.value = "";
                }}
              />
              {camera && (
                <Button
                  variant="ghost"
                  className="justify-self-center rounded-full text-neutral-300 hover:bg-white/10 hover:text-neutral-50"
                  onClick={() => fileRef.current?.click()}
                >
                  <ImagePlus />
                  {t("docs.scan.choosePhotos")}
                </Button>
              )}
            </footer>
          </>
        )}

        <Dialog open={confirm} onOpenChange={setConfirm}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>{t("docs.scan.discardTitle")}</DialogTitle>
              <DialogDescription>
                {t("docs.scan.discardBody", { count: pages.length + adding })}
              </DialogDescription>
            </DialogHeader>
            <DialogFooter>
              <Button variant="ghost" className="rounded-full" onClick={() => setConfirm(false)}>
                {t("docs.scan.keep")}
              </Button>
              <Button
                variant="destructive"
                className="rounded-full"
                onClick={() => {
                  if (scanId) discard.mutate(scanId);
                  setConfirm(false);
                  onClose();
                }}
              >
                {t("docs.scan.discard")}
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </DialogContent>
    </Dialog>
  );
}

/** The back camera, full size, with a shutter. */
function CameraView({
  onShot,
  onUnavailable,
}: {
  onShot: (photo: Blob) => void;
  onUnavailable: () => void;
}) {
  const { t } = useTranslation();
  const video = useRef<HTMLVideoElement>(null);
  const [ready, setReady] = useState(false);
  const [flash, setFlash] = useState(false);
  const unavailable = useRef(onUnavailable);
  unavailable.current = onUnavailable;

  useEffect(() => {
    let stream: MediaStream | undefined;
    let stopped = false;
    navigator.mediaDevices
      .getUserMedia({
        video: {
          facingMode: { ideal: "environment" },
          width: { ideal: 3840 },
          height: { ideal: 2160 },
        },
        audio: false,
      })
      .then((s) => {
        if (stopped) {
          for (const track of s.getTracks()) track.stop();
          return;
        }
        stream = s;
        if (video.current) {
          video.current.srcObject = s;
          void video.current.play();
        }
      })
      .catch(() => unavailable.current());
    return () => {
      stopped = true;
      for (const track of stream?.getTracks() ?? []) track.stop();
    };
  }, []);

  const shoot = () => {
    const v = video.current;
    if (!v?.videoWidth) return;
    const canvas = document.createElement("canvas");
    canvas.width = v.videoWidth;
    canvas.height = v.videoHeight;
    canvas.getContext("2d")?.drawImage(v, 0, 0);
    canvas.toBlob((blob) => blob && onShot(blob), "image/jpeg", 0.92);
    setFlash(true);
    setTimeout(() => setFlash(false), 120);
  };

  return (
    <div className="relative h-full">
      <video
        ref={video}
        playsInline
        muted
        onLoadedData={() => setReady(true)}
        className="h-full w-full object-contain"
      />
      <div
        className={cn(
          "pointer-events-none absolute inset-0 bg-white transition-opacity duration-100",
          flash ? "opacity-60" : "opacity-0",
        )}
      />
      <button
        type="button"
        aria-label={t("docs.scan.takePhoto")}
        disabled={!ready}
        onClick={shoot}
        className="absolute bottom-4 left-1/2 grid size-18 -translate-x-1/2 place-items-center rounded-full border-4 border-white/80 transition-transform active:scale-95 disabled:opacity-40"
      >
        <span className="size-14 rounded-full bg-white" />
      </button>
    </div>
  );
}

/** A page in the strip: its finished preview and number. */
function PageThumb({
  scanId,
  page,
  onOpen,
}: {
  scanId: string | null;
  page: ScanPage;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  const image = useScanPageImage(scanId, page);
  const url = useObjectUrl(image.data);
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-label={t("docs.scan.adjust", { n: page.ord + 1 })}
      className="relative block h-24 overflow-hidden rounded-lg bg-white/10"
    >
      {url ? (
        <img src={url} alt="" className="h-full w-auto max-w-32 object-contain" />
      ) : (
        <Skeleton className="h-full w-18" />
      )}
      <span className="absolute right-1 bottom-1 rounded-full bg-black/70 px-1.5 text-[11px] tabular-nums">
        {page.ord + 1}
      </span>
    </button>
  );
}

/** Move a page's corners over its photo, turn it, change its colour mode, move or remove it. */
function PageEditor({
  scanId,
  page,
  count,
  onDone,
}: {
  scanId: string;
  page: ScanPage;
  count: number;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const photo = useScanPageImage(scanId, { id: page.id, version: 0 }, "photo");
  const preview = useScanPageImage(scanId, page);
  const photoUrl = useObjectUrl(photo.data);
  const previewUrl = useObjectUrl(preview.data);
  const update = useUpdateScanPage();
  const remove = useDeleteScanPage();
  const [corners, setCorners] = useState<ScanPoint[]>(page.corners);
  const frame = useRef<HTMLDivElement>(null);
  const dragging = useRef<number | null>(null);
  const valid = scanCornersValid(corners);
  const changed = JSON.stringify(corners) !== JSON.stringify(page.corners);

  const change = useCallback(
    (body: { rotation?: number; mode?: ScanMode; ord?: number; corners?: ScanPoint[] }) =>
      update.mutate(
        // Corners being moved go along, so the preview shows them.
        { scanId, pageId: page.id, ...(changed && valid ? { corners } : {}), ...body },
        { onError: (err) => toast.error(errorMessage(err, t)) },
      ),
    [update, scanId, page.id, t, changed, valid, corners],
  );

  const place = (i: number, x: number, y: number) =>
    setCorners((c) =>
      c.map((p, j) =>
        j === i ? { x: Math.min(1, Math.max(0, x)), y: Math.min(1, Math.max(0, y)) } : p,
      ),
    );

  const onMove = (e: PointerEvent) => {
    const i = dragging.current;
    const r = frame.current?.getBoundingClientRect();
    if (i === null || !r) return;
    place(i, (e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height);
  };

  const onKey = (i: number, e: KeyboardEvent) => {
    const step = e.shiftKey ? 0.02 : 0.005;
    const d = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    }[e.key];
    const p = corners[i];
    if (!d || !p) return;
    e.preventDefault();
    place(i, p.x + (d[0] ?? 0), p.y + (d[1] ?? 0));
  };

  const done = () => {
    if (changed && valid) change({ corners });
    onDone();
  };

  const points = corners.map((p) => `${p.x},${p.y}`).join(" ");

  return (
    <>
      <div className="grid min-h-0 flex-1 place-items-center p-6 [container-type:size]">
        {photoUrl ? (
          <div
            ref={frame}
            className="relative touch-none select-none"
            // As big as fits, keeping the photo's proportions.
            style={{
              aspectRatio: `${page.width} / ${page.height}`,
              width: `min(100cqw, 100cqh * ${page.width / page.height})`,
            }}
            onPointerMove={onMove}
            onPointerUp={() => {
              dragging.current = null;
            }}
          >
            <img src={photoUrl} alt="" className="h-full w-full object-fill" draggable={false} />
            <svg
              viewBox="0 0 1 1"
              preserveAspectRatio="none"
              className="pointer-events-none absolute inset-0 h-full w-full"
              aria-hidden
            >
              <polygon
                points={points}
                className={cn(
                  valid ? "fill-brand/15 stroke-brand" : "fill-destructive/15 stroke-destructive",
                )}
                strokeWidth={2}
                vectorEffect="non-scaling-stroke"
              />
            </svg>
            {corners.map((p, i) => (
              <button
                key={CORNERS[i]}
                type="button"
                aria-label={t(`docs.scan.corners.${CORNERS[i]}`)}
                data-corner={CORNERS[i]}
                className="absolute grid size-11 -translate-x-1/2 -translate-y-1/2 cursor-grab touch-none place-items-center rounded-full active:cursor-grabbing"
                style={{ left: `${p.x * 100}%`, top: `${p.y * 100}%` }}
                onPointerDown={(e) => {
                  e.currentTarget.setPointerCapture(e.pointerId);
                  dragging.current = i;
                }}
                onPointerMove={onMove}
                onPointerUp={() => {
                  dragging.current = null;
                }}
                onKeyDown={(e) => onKey(i, e)}
              >
                <span className="size-5 rounded-full border-2 border-white bg-brand shadow" />
              </button>
            ))}
          </div>
        ) : (
          <Skeleton className="h-2/3 w-1/2" />
        )}
      </div>

      <footer className="grid gap-3 p-3 pb-[max(0.75rem,env(safe-area-inset-bottom))]">
        <p className="min-h-5 text-center text-xs text-neutral-400" aria-live="polite">
          {!valid
            ? t("docs.scan.cornersInvalid")
            : !page.detected && !changed
              ? t("docs.scan.notFound")
              : ""}
        </p>
        <div className="flex flex-wrap items-center justify-center gap-2">
          {previewUrl && (
            <img src={previewUrl} alt="" className="h-12 w-auto rounded bg-white object-contain" />
          )}
          <Select value={page.mode} onValueChange={(v) => change({ mode: v as ScanMode })}>
            <SelectTrigger
              className="h-(--control-sm) w-40 rounded-full border-white/15 bg-white/5"
              aria-label={t("docs.scan.mode")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {scanModes.map((m) => (
                <SelectItem key={m} value={m}>
                  {t(`docs.scan.modes.${m}`)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <EditorButton
            label={t("docs.scan.rotate")}
            onClick={() => change({ rotation: (page.rotation + 90) % 360 })}
          >
            <RotateCw />
          </EditorButton>
          <EditorButton label={t("docs.scan.wholePhoto")} onClick={() => setCorners(WHOLE)}>
            <Maximize />
          </EditorButton>
          <EditorButton
            label={t("docs.scan.moveEarlier")}
            disabled={page.ord === 0}
            onClick={() => change({ ord: page.ord - 1 })}
          >
            <ArrowLeft />
          </EditorButton>
          <EditorButton
            label={t("docs.scan.moveLater")}
            disabled={page.ord >= count - 1}
            onClick={() => change({ ord: page.ord + 1 })}
          >
            <ArrowRight />
          </EditorButton>
          <EditorButton
            label={t("docs.scan.remove")}
            onClick={() =>
              remove.mutate(
                { scanId, pageId: page.id },
                { onSuccess: onDone, onError: (err) => toast.error(errorMessage(err, t)) },
              )
            }
          >
            <Trash2 />
          </EditorButton>
        </div>
        <Button
          className="h-11 w-full justify-self-center rounded-full px-6 sm:w-auto bg-brand text-brand-foreground hover:bg-brand/90"
          disabled={!valid}
          onClick={done}
        >
          <Check />
          {t("docs.scan.done")}
        </Button>
      </footer>
    </>
  );
}

function EditorButton({
  label,
  onClick,
  disabled,
  children,
}: {
  label: string;
  onClick: () => void;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <Button
      variant="ghost"
      size="icon"
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={onClick}
      className="size-(--control-sm) rounded-full text-neutral-50 hover:bg-white/10 hover:text-neutral-50"
    >
      {children}
    </Button>
  );
}
