import {
  type Compression,
  type CompressionEstimate,
  formatBytes,
  type PhotoSettings,
  useCompressLibrary,
  useCompressPhoto,
  useEstimateCompression,
  usePhotoCompression,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Choice, Group, NumberField } from "@/components/settings-fields";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { errorMessage } from "@/lib/errors";

const ORIGINAL = "original";

/** The Storage group of the household's Photos settings: keep originals or compress, how, and
 * compressing what is already in the library. */
export function StorageGroup({
  s,
  canEdit,
  set,
}: {
  s: PhotoSettings;
  canEdit: boolean;
  set: (c: Compression) => void;
}) {
  const { t } = useTranslation();
  const status = usePhotoCompression(canEdit).data;
  const enc = status?.encoders;
  const c = s.compression;
  const put = <K extends keyof Compression>(k: K, v: Compression[K]) => set({ ...c, [k]: v });
  const missing = t("compression.unavailable");
  const opt = (v: string, label: string, ok = true): [string, string, boolean] => [
    v,
    ok ? label : `${label} (${missing})`,
    !ok,
  ];
  const size = (v: number | null) => (v === null ? ORIGINAL : String(v));
  const parse = (v: string) => (v === ORIGINAL ? null : Number(v));
  return (
    <Group title={t("compression.title")}>
      <Choice
        label={t("compression.mode")}
        hint={t("compression.modeHint")}
        value={c.mode}
        disabled={!canEdit}
        onChange={(v) => put("mode", v as Compression["mode"])}
        options={[
          ["original", t("compression.original")],
          ["compressed", t("compression.compressed")],
        ]}
      />
      {c.mode === "compressed" && (
        <>
          <h4 className="text-sm font-medium">{t("compression.photos")}</h4>
          <Choice
            label={t("compression.format")}
            hint={t("compression.formatHint")}
            value={c.format}
            disabled={!canEdit}
            onChange={(v) => put("format", v as Compression["format"])}
            options={[
              opt("jpeg", "JPEG"),
              opt("webp", "WebP", enc?.webp ?? true),
              opt("avif", "AVIF", enc?.avif ?? true),
            ]}
          />
          <NumberField
            label={t("compression.quality")}
            unit={t("compression.qualityUnit")}
            value={c.quality}
            min={50}
            max={95}
            disabled={!canEdit}
            onChange={(n) => put("quality", n)}
          />
          <Choice
            label={t("compression.maxSide")}
            hint={t("compression.maxSideHint")}
            value={size(c.max_side)}
            disabled={!canEdit}
            onChange={(v) => put("max_side", parse(v))}
            options={[
              [ORIGINAL, t("compression.keepSize")],
              ["4096", "4096 px"],
              ["3072", "3072 px"],
              ["2048", "2048 px"],
            ]}
          />
          <Choice
            label={t("compression.exif")}
            hint={t("compression.exifHint")}
            value={c.exif}
            disabled={!canEdit}
            onChange={(v) => put("exif", v as Compression["exif"])}
            options={[
              ["all", t("compression.exifAll")],
              ["no_location", t("compression.exifNoLocation")],
              ["none", t("compression.exifNone")],
            ]}
          />
          <h4 className="text-sm font-medium">{t("compression.videos")}</h4>
          <Choice
            label={t("compression.codec")}
            hint={t("compression.codecHint")}
            value={c.video_codec}
            disabled={!canEdit}
            onChange={(v) => put("video_codec", v as Compression["video_codec"])}
            options={[
              opt("h264", "H.264", enc?.h264 ?? true),
              opt("hevc", "H.265 / HEVC", enc?.hevc ?? true),
            ]}
          />
          <NumberField
            label={t("compression.crf")}
            unit={t("compression.crfUnit")}
            value={c.video_crf}
            min={18}
            max={34}
            disabled={!canEdit}
            onChange={(n) => put("video_crf", n)}
          />
          <Choice
            label={t("compression.videoMax")}
            hint={t("compression.videoMaxHint")}
            value={size(c.video_max)}
            disabled={!canEdit}
            onChange={(v) => put("video_max", parse(v))}
            options={[
              [ORIGINAL, t("compression.keepSize")],
              ["2160", "4K (2160p)"],
              ["1080", "1080p"],
              ["720", "720p"],
            ]}
          />
          <Choice
            label={t("compression.audio")}
            hint={t("compression.audioHint")}
            value={String(c.audio_kbps)}
            disabled={!canEdit}
            onChange={(v) => put("audio_kbps", Number(v))}
            options={[
              ["96", "AAC 96 kbit/s"],
              ["128", "AAC 128 kbit/s"],
              ["192", "AAC 192 kbit/s"],
            ]}
          />
        </>
      )}
      {canEdit && <LibraryCard compression={c} />}
    </Group>
  );
}

/** What compression saved so far, and compressing the photos still stored as originals. */
function LibraryCard({ compression }: { compression: Compression }) {
  const { t, i18n } = useTranslation();
  const status = usePhotoCompression().data;
  const estimate = useEstimateCompression();
  const run = useCompressLibrary();
  const [confirm, setConfirm] = useState(false);
  const [guess, setGuess] = useState<CompressionEstimate | null>(null);
  if (!status) return null;
  const bytes = (n: number) => formatBytes(n, i18n.language);
  const on = compression.mode === "compressed";
  if (!on && status.compressed === 0) return null;
  return (
    <div className="panel grid gap-3 p-4 text-sm" data-testid="compression-library">
      {status.compressed > 0 && (
        <p>
          {t("compression.saved", { count: status.compressed, saved: bytes(status.saved_bytes) })}
        </p>
      )}
      {on && status.running && (
        <p>
          {t("compression.running")}{" "}
          <Link to="/household/$section" params={{ section: "activity" }} className="underline">
            {t("compression.followActivity")}
          </Link>
        </p>
      )}
      {on && !status.running && status.waiting > 0 && (
        <>
          <p className="text-muted-foreground">
            {t("compression.waiting", { count: status.waiting, size: bytes(status.waiting_bytes) })}
          </p>
          {guess && (
            <p data-testid="compression-estimate">
              {t("compression.estimate", {
                after: bytes(guess.after_bytes),
                saved: bytes(Math.max(0, guess.waiting_bytes - guess.after_bytes)),
                count: guess.sampled,
              })}
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            <Button
              variant="outline"
              disabled={estimate.isPending}
              onClick={() =>
                estimate.mutate(compression, {
                  onSuccess: setGuess,
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {estimate.isPending ? t("compression.estimating") : t("compression.estimateButton")}
            </Button>
            <Button onClick={() => setConfirm(true)}>{t("compression.compressLibrary")}</Button>
          </div>
        </>
      )}
      <Dialog open={confirm} onOpenChange={setConfirm}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("compression.confirmTitle")}</DialogTitle>
            <DialogDescription>
              {t("compression.confirmBody", {
                count: status.waiting,
                size: bytes(status.waiting_bytes),
              })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setConfirm(false)}>
              {t("photos.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={run.isPending}
              onClick={() =>
                run.mutate(undefined, {
                  onSuccess: () => {
                    setConfirm(false);
                    setGuess(null);
                    toast.success(t("compression.started"));
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {t("compression.confirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

/** Confirm compressing one photo or video now, with the household's Storage settings. */
export function CompressDialog({
  item,
  onClose,
}: {
  item: { id: string; name: string } | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const compress = useCompressPhoto();
  return (
    <Dialog open={!!item} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle className="break-words">
            {t("itemMenu.compressTitle", { name: item?.name ?? "" })}
          </DialogTitle>
          <DialogDescription>{t("itemMenu.compressBody")}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("photos.cancel")}
          </Button>
          <Button
            variant="destructive"
            disabled={compress.isPending}
            onClick={() =>
              item &&
              compress.mutate(item.id, {
                onSuccess: () => {
                  toast.success(t("itemMenu.compressing"));
                  onClose();
                },
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {t("itemMenu.compressConfirm")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
