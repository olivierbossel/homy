import { type Contact, useContactVcard, vcardWithoutPhoto } from "@homy/core";
import { Download, Loader2, Share2 } from "lucide-react";
import QRCode from "qrcode";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";

function fileName(c: Contact) {
  return `${c.name.replace(/[\\/:*?"<>|]+/g, "_").trim() || "contact"}.vcf`;
}

/** Download a vCard file. */
export function saveVcard(text: string, name: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/vcard" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** Share one contact: a QR code a phone camera adds, the system share sheet, or a .vcf file. */
export function ShareDialog({
  contact,
  onClose,
}: {
  contact: Contact | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const vcard = useContactVcard();
  const [text, setText] = useState<string | null>(null);
  const [qr, setQr] = useState<string | null>(null);
  const [tooBig, setTooBig] = useState(false);
  const id = contact?.id;

  // biome-ignore lint/correctness/useExhaustiveDependencies: fetch once per contact
  useEffect(() => {
    setText(null);
    setQr(null);
    setTooBig(false);
    if (!id) return;
    vcard.mutate(id, {
      onSuccess: (v) => {
        setText(v);
        QRCode.toString(vcardWithoutPhoto(v), { type: "svg", margin: 1, errorCorrectionLevel: "L" })
          .then(setQr)
          .catch(() => setTooBig(true));
      },
      onError: (e) => toast.error(errorMessage(e, t)),
    });
  }, [id]);

  const file = contact && text ? new File([text], fileName(contact), { type: "text/vcard" }) : null;
  const canShare =
    !!file && typeof navigator.canShare === "function" && navigator.canShare({ files: [file] });

  return (
    <Dialog open={!!contact} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>{t("contacts.share.title", { name: contact?.name ?? "" })}</DialogTitle>
          <DialogDescription>{t("contacts.share.hint")}</DialogDescription>
        </DialogHeader>
        <div className="grid justify-items-center gap-4">
          {qr ? (
            <div
              role="img"
              aria-label={t("contacts.share.qr")}
              className="size-64 rounded-2xl bg-white p-3 [&_svg]:size-full"
              // biome-ignore lint/security/noDangerouslySetInnerHtml: SVG made locally by `qrcode`
              dangerouslySetInnerHTML={{ __html: qr }}
            />
          ) : tooBig ? (
            <p className="text-sm text-muted-foreground">{t("contacts.share.tooBig")}</p>
          ) : (
            <Skeleton className="size-64 rounded-2xl" />
          )}
          <div className="flex flex-wrap justify-center gap-2">
            {canShare && (
              <Button
                className="h-11 rounded-full px-5"
                onClick={() => file && navigator.share({ files: [file] }).catch(() => {})}
              >
                <Share2 />
                {t("contacts.share.send")}
              </Button>
            )}
            <Button
              variant="outline"
              className="h-11 rounded-full px-5"
              disabled={!text}
              onClick={() => contact && text && saveVcard(text, fileName(contact))}
            >
              {text ? <Download /> : <Loader2 className="animate-spin" />}
              {t("contacts.share.download")}
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
