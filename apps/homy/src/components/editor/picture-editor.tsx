import {
  ApiError,
  type Crop,
  copyName,
  cropOf,
  cssFilter,
  type EditableFile,
  type ImageEdit,
  isEdited,
  listsVersions,
  mirror,
  straightenZoom,
  takesCopies,
  turnedRatio,
  turnLeft,
  turnRight,
  UNTOUCHED,
  useFileEdit,
  WHOLE,
} from "@homy/core";
import {
  Copy,
  FlipHorizontal2,
  History,
  Loader2,
  RotateCcwSquare,
  RotateCwSquare,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useObjectUrl } from "@/components/file-preview";
import { ItemMenuButton } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { ChangedDialog, LeaveDialog, useKeepTab } from "./asks";
import { CropFrame } from "./crop-frame";
import { showVersions, useEditor } from "./store";

/** Shapes to crop to, lying; a standing picture gets them standing. */
const SHAPES: Record<string, number> = { "4:3": 4 / 3, "3:2": 3 / 2, "16:9": 16 / 9 };
const LIGHT = ["brightness", "contrast", "saturation"] as const;

/**
 * The editor of pictures, in a large window: crop, straighten, turn, mirror, light. It shows
 * what the edit will give; the server does it to the full-size file when it is saved.
 */
export function PictureEditor({
  initial,
  onClose,
}: {
  initial: EditableFile;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const { read, editPicture } = useFileEdit();
  const [file, setFile] = useState(initial);
  const [content, setContent] = useState<Blob>();
  const [error, setError] = useState("");
  const [size, setSize] = useState<{ width: number; height: number } | null>(null);
  const [edit, setEdit] = useState<ImageEdit>(UNTOUCHED);
  const [shape, setShape] = useState("free");
  const [tool, setTool] = useState<"crop" | "adjust">("crop");
  const [saving, setSaving] = useState(false);
  const [asking, setAsking] = useState<"leave" | "changed" | null>(null);
  const url = useObjectUrl(content);
  const dirty = isEdited(edit);
  useKeepTab(dirty);

  const load = async (live = () => true as boolean) => {
    try {
      const got = await read(file);
      if (!live()) return;
      setContent(got.content);
      // A Live Photo is only copied, whatever the server says of its file.
      setFile({ ...got.file, copyOnly: initial.copyOnly || got.file.copyOnly });
      setEdit(UNTOUCHED);
      setShape("free");
    } catch (e) {
      if (live()) setError(errorMessage(e, t));
    }
  };
  const again = useRef(load);
  again.current = load;
  const restored = useEditor((s) => s.restored);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `restored` says to read it again
  useEffect(() => {
    let live = true;
    void again.current(() => live);
    return () => {
      live = false;
    };
  }, [restored]);

  const store = async (asCopy: boolean) => {
    if (saving || !size) return;
    setSaving(true);
    try {
      const copy = asCopy || !!file.copyOnly;
      const name = copyName(file.name, (stem) => t("editor.copyName", { name: stem }));
      await editPicture(file, edit, copy ? name : undefined);
      toast.success(copy ? t("editor.copySaved", { name }) : t("editor.pictureSaved"));
      onClose();
    } catch (e) {
      if (e instanceof ApiError && e.code === "changed") setAsking("changed");
      else toast.error(errorMessage(e, t));
    } finally {
      setSaving(false);
    }
  };
  const leave = () => (dirty ? setAsking("leave") : onClose());

  const ratio = size ? turnedRatio(size.width, size.height, edit.turns) : 1;
  /** A shape as parts of the picture, which is itself `ratio` wide. */
  const shapeOf = (name: string, r = ratio): number | null => {
    if (name === "free") return null;
    if (name === "original") return 1;
    const lying = name === "square" ? 1 : (SHAPES[name] ?? 1);
    return (r < 1 ? 1 / lying : lying) / r;
  };
  const pick = (name: string) => {
    setShape(name);
    const s = shapeOf(name);
    if (s) setCrop(cropOf(s, edit.crop ?? WHOLE));
  };
  const setCrop = (c: Crop) => {
    const whole = c.x < 0.001 && c.y < 0.001 && c.width > 0.999 && c.height > 0.999;
    setEdit((e) => ({ ...e, crop: whole ? null : c }));
  };

  const odd = edit.turns % 2 === 1;
  const ready = !!url && !!size;
  const canSave = ready && dirty && !saving;

  return (
    <Dialog open onOpenChange={(o) => !o && leave()}>
      <DialogContent
        size="work"
        showCloseButton={false}
        aria-describedby={undefined}
        data-testid="picture-editor"
        className="flex flex-col bg-popover pb-[env(safe-area-inset-bottom)] text-popover-foreground"
        onKeyDown={(e) => {
          if ((e.metaKey || e.ctrlKey) && !e.altKey && e.key.toLowerCase() === "s") {
            e.preventDefault();
            if (canSave) void store(false);
          }
        }}
      >
        <header className="flex items-center gap-2 border-b border-border p-3 pt-[max(0.75rem,env(safe-area-inset-top))]">
          <Button variant="ghost" size="icon" aria-label={t("editor.close")} onClick={leave}>
            <X />
          </Button>
          <div className="min-w-0 flex-1">
            <DialogTitle className="truncate leading-normal">{file.name}</DialogTitle>
            <p className="truncate text-xs text-muted-foreground" aria-live="polite">
              {file.copyOnly
                ? t(file.app === "photos" ? "editor.onlyCopyLive" : "editor.onlyCopy")
                : dirty && t("editor.unsaved")}
            </p>
          </div>
          <ItemMenuButton
            label={t("itemMenu.actions", { name: file.name })}
            className="size-(--control)"
            actions={[
              {
                label: t("editor.reset"),
                icon: RotateCcwSquare,
                disabled: !dirty,
                onSelect: () => {
                  setEdit(UNTOUCHED);
                  setShape("free");
                },
              },
              takesCopies(file) && {
                label: t("editor.saveCopy"),
                icon: Copy,
                disabled: !canSave,
                onSelect: () => void store(true),
              },
              listsVersions(file) && {
                label: t("editor.versions"),
                icon: History,
                onSelect: () => showVersions(file),
              },
            ]}
          />
          <Button
            className="rounded-full px-5 aria-disabled:opacity-50"
            aria-disabled={!canSave}
            onClick={() => canSave && void store(false)}
          >
            {saving && <Loader2 className="animate-spin" />}
            {file.copyOnly ? t("editor.saveCopy") : t("editor.save")}
          </Button>
        </header>

        <div className="relative min-h-0 flex-1 overflow-hidden bg-neutral-950 p-6">
          {error ? (
            <p role="alert" className="grid size-full place-items-center text-center text-white/80">
              {error}
            </p>
          ) : (
            <div className="@container-[size] grid size-full place-items-center">
              {!ready && <Loader2 className="absolute size-6 animate-spin text-white/60" />}
              {url && (
                <div
                  data-crop-box
                  className={cn("relative", !size && "invisible")}
                  style={{ width: `min(100cqw, 100cqh * ${ratio})`, aspectRatio: ratio }}
                >
                  <div className="@container-[size] absolute inset-0 overflow-hidden">
                    <img
                      src={url}
                      alt={t("editor.editOf", { name: file.name })}
                      draggable={false}
                      onLoad={(e) =>
                        setSize({
                          width: e.currentTarget.naturalWidth,
                          height: e.currentTarget.naturalHeight,
                        })
                      }
                      onError={() => setError(t("editor.cantShow"))}
                      className="absolute top-1/2 left-1/2 max-w-none select-none"
                      style={{
                        width: odd ? "100cqh" : "100cqw",
                        height: odd ? "100cqw" : "100cqh",
                        filter: cssFilter(edit),
                        // Read from the end: turned, mirrored, then straightened, as the server does.
                        transform: `translate(-50%, -50%) scale(${straightenZoom(ratio, edit.angle)}) rotate(${edit.angle}deg) scaleX(${edit.flip ? -1 : 1}) rotate(${edit.turns * 90}deg)`,
                      }}
                    />
                    {edit.crop && (
                      <div
                        className="pointer-events-none absolute shadow-[0_0_0_200vmax_rgb(0_0_0/0.6)]"
                        style={{
                          left: `${edit.crop.x * 100}%`,
                          top: `${edit.crop.y * 100}%`,
                          width: `${edit.crop.width * 100}%`,
                          height: `${edit.crop.height * 100}%`,
                        }}
                      />
                    )}
                  </div>
                  {size && tool === "crop" && (
                    <CropFrame
                      crop={edit.crop ?? WHOLE}
                      shape={shapeOf(shape)}
                      onChange={setCrop}
                    />
                  )}
                </div>
              )}
            </div>
          )}
        </div>

        <div className="grid gap-3 border-t border-border p-3 sm:px-6">
          <Tabs value={tool} onValueChange={(v) => setTool(v as typeof tool)} className="mx-auto">
            <TabsList>
              <TabsTrigger value="crop">{t("editor.crop")}</TabsTrigger>
              <TabsTrigger value="adjust">{t("editor.adjust")}</TabsTrigger>
            </TabsList>
          </Tabs>
          {tool === "crop" ? (
            <div className="mx-auto flex w-full max-w-3xl flex-wrap items-center justify-center gap-x-4 gap-y-1">
              <div className="flex items-center gap-1">
                {(
                  [
                    ["turnLeft", RotateCcwSquare, turnLeft],
                    ["turnRight", RotateCwSquare, turnRight],
                    ["mirror", FlipHorizontal2, mirror],
                  ] as const
                ).map(([name, Icon, change]) => (
                  <Button
                    key={name}
                    variant="ghost"
                    size="icon"
                    aria-label={t(`editor.${name}`)}
                    title={t(`editor.${name}`)}
                    disabled={!ready}
                    onClick={() => setEdit(change)}
                  >
                    <Icon />
                  </Button>
                ))}
                <Select value={shape} onValueChange={pick} disabled={!ready}>
                  <SelectTrigger className="ml-2 w-auto" aria-label={t("editor.shape")}>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="free">{t("editor.shapeFree")}</SelectItem>
                    <SelectItem value="original">{t("editor.shapeOriginal")}</SelectItem>
                    <SelectItem value="square">{t("editor.shapeSquare")}</SelectItem>
                    {Object.keys(SHAPES).map((s) => (
                      <SelectItem key={s} value={s}>
                        {s}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <Value
                label={t("editor.straighten")}
                value={edit.angle}
                max={45}
                text={t("editor.degrees", { n: edit.angle })}
                disabled={!ready}
                onChange={(angle) => setEdit((e) => ({ ...e, angle }))}
              />
            </div>
          ) : (
            <div className="mx-auto grid w-full max-w-3xl gap-x-6 sm:grid-cols-3">
              {LIGHT.map((k) => (
                <Value
                  key={k}
                  label={t(`editor.${k}`)}
                  value={edit[k]}
                  max={100}
                  text={String(edit[k])}
                  disabled={!ready}
                  onChange={(v) => setEdit((e) => ({ ...e, [k]: v }))}
                />
              ))}
            </div>
          )}
        </div>
      </DialogContent>

      <LeaveDialog
        name={file.name}
        open={asking === "leave"}
        onStay={() => setAsking(null)}
        onLeave={onClose}
      />
      <ChangedDialog
        name={file.name}
        open={asking === "changed"}
        busy={saving}
        onStay={() => setAsking(null)}
        onReload={() => {
          setAsking(null);
          void load();
        }}
        onCopy={takesCopies(file) ? () => void store(true) : undefined}
      />
    </Dialog>
  );
}

/** A value from `-max` to `max`, with its name and how much it is. */
function Value({
  label,
  value,
  max,
  text,
  disabled,
  onChange,
}: {
  label: string;
  value: number;
  max: number;
  text: string;
  disabled: boolean;
  onChange: (v: number) => void;
}) {
  return (
    <div className="min-w-52 flex-1">
      <div className="flex justify-between text-sm" aria-hidden>
        <span>{label}</span>
        <span className="text-muted-foreground tabular-nums">{text}</span>
      </div>
      <Slider
        label={label}
        valueText={text}
        min={-max}
        max={max}
        step={1}
        value={[value]}
        disabled={disabled}
        onValueChange={([v]) => onChange(v ?? 0)}
      />
    </div>
  );
}
