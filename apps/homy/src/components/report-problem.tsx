import { useHomy, useReportProblem } from "@homy/core";
import { type FormEvent, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { create } from "zustand";
import { focusMain } from "@/components/shell/keyboard";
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
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";

const useOpen = create<{ open: boolean }>(() => ({ open: false }));

/** Ask the member what went wrong. */
export const reportProblem = () => useOpen.setState({ open: true });

/** One for the whole app, outside its pages: it must open when they are broken. */
export function ReportProblemDialog() {
  const { t } = useTranslation();
  const open = useOpen((s) => s.open);
  const { problems } = useHomy();
  const report = useReportProblem();
  const [text, setText] = useState("");
  const opener = useRef<HTMLElement | null>(null);
  const close = () => useOpen.setState({ open: false });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!text.trim() || report.isPending) return;
    report.mutate(
      { text, screen: problems.info.screen().path },
      {
        onSuccess: () => {
          setText("");
          close();
          toast.success(t("report.sent"));
        },
      },
    );
  };
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (o) return;
        report.reset();
        close();
      }}
    >
      <DialogContent
        className="max-h-[90dvh] overflow-y-auto"
        onOpenAutoFocus={() => {
          const el = document.activeElement as HTMLElement | null;
          // Opened from the member's menu, which closes: focus goes back to its button.
          const button = el?.closest("[role=menu]")?.getAttribute("aria-labelledby");
          opener.current = button ? document.getElementById(button) : el;
        }}
        onCloseAutoFocus={(e) => {
          e.preventDefault();
          const el = opener.current;
          if (el?.isConnected && el !== document.body) el.focus({ preventScroll: true });
          else focusMain();
        }}
      >
        <form className="grid gap-5" onSubmit={submit}>
          <DialogHeader>
            <DialogTitle>{t("report.title")}</DialogTitle>
            <DialogDescription>{t("report.hint")}</DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="report-text">{t("report.text")}</Label>
            <Textarea
              id="report-text"
              value={text}
              maxLength={4000}
              required
              className="min-h-32"
              aria-describedby="report-about"
              onChange={(e) => setText(e.target.value)}
            />
          </div>
          <div id="report-about" className="grid gap-2 text-sm text-muted-foreground">
            <p>{t("report.readers")}</p>
            <p>{t("report.withIt", { version: problems.info.version })}</p>
          </div>
          {report.error && (
            <p role="alert" className="text-sm text-destructive">
              {errorMessage(report.error, t)}
            </p>
          )}
          <DialogFooter>
            <Button type="button" variant="outline" className="rounded-full px-5" onClick={close}>
              {t("report.cancel")}
            </Button>
            <Button
              type="submit"
              className="rounded-full px-5"
              disabled={!text.trim() || report.isPending}
            >
              {t("report.send")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
