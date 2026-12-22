import { useSendToInbox } from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { errorMessage } from "@/lib/errors";

/** Upload picked or captured files to the inbox, one by one, with progress and result toasts. */
export function useSendFiles({ linkToInbox = false } = {}) {
  const { t } = useTranslation();
  const send = useSendToInbox();
  const navigate = useNavigate();
  const sendFiles = async (files: FileList | null) => {
    const list = Array.from(files ?? []);
    if (!list.length) return;
    const id = toast.loading(t("inbox.sending"));
    let ok = 0;
    for (const file of list) {
      try {
        await send.mutateAsync({ file, filename: file.name || "photo.jpg" });
        ok++;
      } catch (err) {
        toast.error(`${file.name}: ${errorMessage(err, t)}`);
      }
    }
    if (!ok) return void toast.dismiss(id);
    toast.success(t("inbox.sent", { count: ok }), {
      id,
      action: linkToInbox
        ? { label: t("inbox.openInbox"), onClick: () => void navigate({ to: "/inbox" }) }
        : undefined,
    });
  };
  return { sendFiles, pending: send.isPending };
}
