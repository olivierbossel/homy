import { useTranslation } from "react-i18next";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Kbd, KbdGroup } from "@/components/ui/kbd";

import { MOD } from "@/lib/keys";

export { MOD };

/** Named in the member's language. */
const CLICK = "files.sc_click";

const SHORTCUTS: [string[][], string][] = [
  [[["↑"], ["↓"], ["←"], ["→"]], "files.sc_move"],
  [
    [
      ["⇧", "↑"],
      ["⇧", "↓"],
    ],
    "files.sc_extend",
  ],
  [[[MOD, CLICK]], "files.sc_select"],
  [[["⇧", CLICK]], "files.sc_range"],
  [[["Enter"], [MOD, "↓"]], "files.sc_open"],
  [[["Backspace"], [MOD, "↑"]], "files.sc_up"],
  [[["Space"]], "files.sc_quickLook"],
  [[[MOD, "A"]], "files.sc_selectAll"],
  [[["Esc"]], "files.sc_close"],
  [[[MOD, "I"]], "files.sc_info"],
  [
    [
      [MOD, "C"],
      [MOD, "X"],
      [MOD, "V"],
    ],
    "files.sc_copy",
  ],
  [[["F2"]], "files.sc_rename"],
  [[["Delete"], [MOD, "Backspace"]], "files.sc_delete"],
  [[[MOD, "⇧", "N"]], "files.sc_newFolder"],
  [[[MOD, "Z"]], "files.sc_undo"],
  [[["Tab"]], "files.sc_pane"],
  [[["/"]], "files.sc_search"],
  [[["?"]], "files.sc_help"],
];

export function ShortcutsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle>{t("files.shortcuts")}</DialogTitle>
          <DialogDescription className="sr-only">{t("files.shortcuts")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <dl className="grid gap-2 text-sm">
            {SHORTCUTS.map(([keys, label]) => (
              <div key={label} className="flex items-center justify-between gap-4">
                <dt>{t(label)}</dt>
                <dd className="flex flex-wrap justify-end gap-1.5">
                  {keys.map((combo) => (
                    <KbdGroup key={combo.join("+")}>
                      {combo.map((k) => (
                        <Kbd key={k}>{k === CLICK ? t(k) : k}</Kbd>
                      ))}
                    </KbdGroup>
                  ))}
                </dd>
              </div>
            ))}
          </dl>
          <p className="text-sm text-muted-foreground">{t("files.sc_drag")}</p>
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
