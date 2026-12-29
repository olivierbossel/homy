import { type Contact, useContactVcard, vcardWithoutPhoto } from "@homy/core";
import { Download, Loader2, Share2 } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { Code } from "./fields";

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

/** One contact as a card: a QR code a phone camera adds, the system share sheet, or a .vcf file. */
export function ContactPanel({ contact }: { contact: Contact }) {
  const { t } = useTranslation();
  const vcard = useContactVcard();
  const [text, setText] = useState<string | null>(null);
  const [tooBig, setTooBig] = useState(false);

  // biome-ignore lint/correctness/useExhaustiveDependencies: fetch once per contact
  useEffect(() => {
    vcard.mutate(contact.id, {
      onSuccess: setText,
      onError: (e) => toast.error(errorMessage(e, t)),
    });
  }, [contact.id]);

  const file = text ? new File([text], fileName(contact), { type: "text/vcard" }) : null;
  const canShare =
    !!file && typeof navigator.canShare === "function" && navigator.canShare({ files: [file] });

  return (
    <div className="grid justify-items-center gap-4">
      <p className="text-sm text-muted-foreground">{t("contacts.share.hint")}</p>
      {tooBig ? (
        <p className="text-sm text-muted-foreground">{t("contacts.share.tooBig")}</p>
      ) : text ? (
        <Code
          text={vcardWithoutPhoto(text)}
          label={t("contacts.share.qr")}
          onTooBig={() => setTooBig(true)}
        />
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
          onClick={() => text && saveVcard(text, fileName(contact))}
        >
          {text ? <Download /> : <Loader2 className="animate-spin" />}
          {t("contacts.share.download")}
        </Button>
      </div>
    </div>
  );
}
