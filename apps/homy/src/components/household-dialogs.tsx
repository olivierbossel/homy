import { useCreateHousehold, useCurrentHousehold, useJoinHousehold } from "@homy/core";
import { Loader2 } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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
import { errorMessage } from "@/lib/errors";

/** Create a household and open it; its owner then picks its apps. */
export function CreateHouseholdDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const create = useCreateHousehold();
  const current = useCurrentHousehold();
  const [name, setName] = useState("");
  const [currency, setCurrency] = useState(current?.currency ?? "CHF");

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-4"
          onSubmit={async (e) => {
            e.preventDefault();
            // Awaited, not callbacks: the switch to the new household can unmount this dialog.
            try {
              const h = await create.mutateAsync({
                name: name.trim(),
                currency: currency.trim() || null,
              });
              toast.success(t("households.created", { name: h.name }));
              onClose();
            } catch (err) {
              toast.error(errorMessage(err, t));
            }
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("households.newTitle")}</DialogTitle>
            <DialogDescription>{t("households.newHint")}</DialogDescription>
          </DialogHeader>
          <div className="grid gap-4 sm:grid-cols-[1fr_7rem]">
            <div className="grid gap-2">
              <Label htmlFor={`${id}-name`}>{t("households.name")}</Label>
              <Input
                id={`${id}-name`}
                value={name}
                placeholder={t("households.namePlaceholder")}
                onChange={(e) => setName(e.target.value)}
                required
                autoFocus
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${id}-currency`}>{t("households.currency")}</Label>
              <Input
                id={`${id}-currency`}
                value={currency}
                maxLength={3}
                className="uppercase"
                onChange={(e) => setCurrency(e.target.value.toUpperCase())}
              />
            </div>
          </div>
          <DialogFooter>
            <Button type="submit" disabled={create.isPending || !name.trim()}>
              {create.isPending && <Loader2 className="animate-spin" />}
              {t("households.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** Join a household with an invite code and open it. */
export function JoinHouseholdDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const join = useJoinHousehold();
  const [code, setCode] = useState("");

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-4"
          onSubmit={async (e) => {
            e.preventDefault();
            try {
              const h = await join.mutateAsync(code);
              toast.success(t("households.joined", { name: h.name }));
              onClose();
            } catch (err) {
              toast.error(errorMessage(err, t));
            }
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("households.joinTitle")}</DialogTitle>
            <DialogDescription>{t("households.joinHint")}</DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-code`}>{t("households.code")}</Label>
            <Input
              id={`${id}-code`}
              value={code}
              autoComplete="off"
              spellCheck={false}
              className="font-mono"
              onChange={(e) => setCode(e.target.value)}
              required
              autoFocus
            />
          </div>
          <DialogFooter>
            <Button type="submit" disabled={join.isPending || !code.trim()}>
              {join.isPending && <Loader2 className="animate-spin" />}
              {t("households.joinAction")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
