import {
  MAX_SIGNATURES,
  type SignatureDrawing,
  useAddSignature,
  useDeleteSignature,
  useSignatures,
} from "@homy/core";
import { Trash2 } from "lucide-react";
import { type PointerEvent, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { boxed } from "./model";
import { Strokes } from "./page";

/** The size of the pad, in the unit of what is drawn on it. */
const PAD = { width: 600, height: 240 };

/** What a member signs with: lines (parts of their box) and its shape, or their name. */
export type Signing = { strokes: number[][]; ratio: number } | { name: string };

const signing = (strokes: number[][]): Signing => {
  const b = boxed(strokes);
  return { strokes: b.strokes, ratio: b.width / b.height };
};

/** Pick a signature: one kept before, one drawn now, or a typed name. */
export function SignDialog({
  open,
  onClose,
  onPick,
}: {
  open: boolean;
  onClose: () => void;
  onPick: (s: Signing) => void;
}) {
  const { t } = useTranslation();
  const mine = useSignatures();
  const add = useAddSignature();
  const remove = useDeleteSignature();
  const [strokes, setStrokes] = useState<number[][]>([]);
  const [how, setHow] = useState("draw");
  const [name, setName] = useState("");
  const [keep, setKeep] = useState(true);
  const keepId = useId();
  const kept = mine.data ?? [];
  const full = kept.length >= MAX_SIGNATURES;
  const ready = how === "draw" ? strokes.length > 0 : name.trim() !== "";

  const use = () => {
    if (how === "type") return onPick({ name: name.trim() });
    if (keep && !full)
      add.mutate({ ...PAD, strokes }, { onError: (e) => toast.error(errorMessage(e, t)) });
    onPick(signing(strokes));
  };
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (!o) onClose();
      }}
    >
      <DialogContent size="lg" data-testid="sign">
        <DialogHeader>
          <DialogTitle>{t("pdf.signTitle")}</DialogTitle>
          <DialogDescription>{t("pdf.signHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody className="grid gap-5">
          {kept.length > 0 && (
            <section className="grid gap-2">
              <h3 className="text-sm text-muted-foreground">{t("pdf.mySignatures")}</h3>
              <ul className="grid gap-2 sm:grid-cols-2">
                {kept.map((s, i) => (
                  <li key={s.id} className="flex items-center gap-1">
                    <button
                      type="button"
                      aria-label={t("pdf.useSignature", { n: i + 1 })}
                      className="flex h-20 min-w-0 flex-1 items-center justify-center rounded-2xl border border-border bg-white p-3 hover:border-primary"
                      onClick={() => onPick(signing(s.drawing.strokes))}
                    >
                      <Kept drawing={s.drawing} />
                    </button>
                    <Button
                      variant="destructive-ghost"
                      size="icon"
                      aria-label={t("pdf.forgetSignature", { n: i + 1 })}
                      disabled={remove.isPending}
                      onClick={() =>
                        remove.mutate(s.id, { onError: (e) => toast.error(errorMessage(e, t)) })
                      }
                    >
                      <Trash2 />
                    </Button>
                  </li>
                ))}
              </ul>
            </section>
          )}
          <Tabs value={how} onValueChange={setHow}>
            <TabsList>
              <TabsTrigger value="draw">{t("pdf.drawIt")}</TabsTrigger>
              <TabsTrigger value="type">{t("pdf.typeIt")}</TabsTrigger>
            </TabsList>
            <TabsContent value="draw" className="grid gap-3 pt-2">
              <Pad strokes={strokes} onChange={setStrokes} />
              <div className="flex min-h-(--control) flex-wrap items-center justify-between gap-2">
                {full ? (
                  <p className="text-sm text-muted-foreground">
                    {t("pdf.keepFull", { n: MAX_SIGNATURES })}
                  </p>
                ) : (
                  <label htmlFor={keepId} className="flex min-h-(--control) items-center gap-3">
                    <Checkbox
                      id={keepId}
                      checked={keep}
                      onCheckedChange={(c) => setKeep(c === true)}
                    />
                    {t("pdf.keep")}
                  </label>
                )}
                <Button variant="ghost" disabled={!strokes.length} onClick={() => setStrokes([])}>
                  {t("pdf.clear")}
                </Button>
              </div>
            </TabsContent>
            <TabsContent value="type" className="pt-2">
              <Input
                aria-label={t("pdf.yourName")}
                placeholder={t("pdf.yourName")}
                autoComplete="name"
                value={name}
                className="font-serif text-xl italic"
                onChange={(e) => setName(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && ready && use()}
              />
            </TabsContent>
          </Tabs>
        </DialogBody>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("docs.cancel")}
          </Button>
          <Button className="rounded-full" disabled={!ready} onClick={use}>
            {t("pdf.use")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function Kept({ drawing }: { drawing: SignatureDrawing }) {
  const b = boxed(drawing.strokes);
  return (
    <span
      className="relative block max-w-full"
      style={{
        aspectRatio: b.width / b.height,
        height: b.width > b.height * 3 ? "auto" : "100%",
        width: b.width > b.height * 3 ? "100%" : undefined,
      }}
    >
      <Strokes strokes={b.strokes} width={b.width} height={b.height} color="#111827" line={6} />
    </span>
  );
}

/** Draw with a finger, a pen or the mouse. */
function Pad({ strokes, onChange }: { strokes: number[][]; onChange: (s: number[][]) => void }) {
  const { t } = useTranslation();
  const drawing = useRef<number[] | null>(null);
  const point = (e: PointerEvent<HTMLElement> | globalThis.PointerEvent, el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    const inside = (v: number, max: number) =>
      Math.round(Math.min(Math.max(v, 0), 1) * max * 10) / 10;
    return [
      inside((e.clientX - r.left) / r.width, PAD.width),
      inside((e.clientY - r.top) / r.height, PAD.height),
    ];
  };
  return (
    <div
      role="img"
      aria-label={t("pdf.pad")}
      data-testid="signature-pad"
      className="relative w-full cursor-crosshair touch-none overflow-hidden rounded-2xl border border-border bg-white"
      style={{ aspectRatio: PAD.width / PAD.height }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        drawing.current = point(e, e.currentTarget);
        onChange([...strokes, drawing.current]);
      }}
      onPointerMove={(e) => {
        const now = drawing.current;
        if (!now) return;
        // Every point the pen went through, not only one for each frame.
        const all = e.nativeEvent.getCoalescedEvents?.() ?? [];
        const el = e.currentTarget;
        drawing.current = now.concat(
          ...(all.length ? all : [e.nativeEvent]).map((c) => point(c, el)),
        );
        onChange([...strokes.slice(0, -1), drawing.current]);
      }}
      onPointerUp={() => {
        drawing.current = null;
      }}
      onPointerCancel={() => {
        drawing.current = null;
      }}
    >
      <span aria-hidden className="absolute inset-x-8 bottom-[22%] border-b border-neutral-300" />
      <Strokes
        strokes={strokes.map((s) => s.map((v, i) => v / (i % 2 ? PAD.height : PAD.width)))}
        {...PAD}
        color="#111827"
        line={5}
      />
    </div>
  );
}
