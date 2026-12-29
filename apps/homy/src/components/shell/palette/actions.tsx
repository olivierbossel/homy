import {
  canTickChore,
  type Found,
  useCanEditIn,
  useCompleteTodo,
  useCurrentHousehold,
  useDownloadDocument,
  useDownloadPhoto,
  useFilesDownload,
  useMe,
  usePayInvoice,
  useReopenInvoice,
  useTickChore,
  useUpdateShoppingItem,
} from "@homy/core";
import { Check, Copy, Download, RotateCcw, Undo2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemAction, shownActions } from "@/components/item-menu";
import { shareEntry, useShareContact, useShareFile } from "@/components/share/ways";
import { useShareAction } from "@/components/spaces";
import { callAction, mailAction } from "@/lib/contact-actions";
import { errorMessage } from "@/lib/errors";
import { saveBlob } from "@/routes/files/save";

/** What can be done to an item from the palette, besides opening it. Nothing here deletes. */
export function useFoundActions(): (f: Found) => ItemAction[] {
  const { t } = useTranslation();
  const me = useMe().data?.user.id;
  const role = useCurrentHousehold()?.role;
  const pay = usePayInvoice();
  const reopen = useReopenInvoice();
  const check = useUpdateShoppingItem();
  const tick = useTickChore();
  const complete = useCompleteTodo();
  const photo = useDownloadPhoto();
  const document = useDownloadDocument();
  const file = useFilesDownload();
  const share = useShareAction();
  const sharedContact = useShareContact();
  const sharedFile = useShareFile();
  const canEdit = useCanEditIn();

  // Awaited: the palette is gone when the answer comes.
  const act = (work: Promise<unknown>, done?: string) =>
    void work
      .then(() => done && toast.success(done))
      .catch((e: unknown) => toast.error(errorMessage(e, t)));
  const download = (name: string, get: () => Promise<Blob>): ItemAction => ({
    label: t("files.download"),
    icon: Download,
    onSelect: () => act(get().then((blob) => saveBlob(blob, name))),
  });
  const copy = (value: string): ItemAction => ({
    label: t("palette.copy", { value }),
    icon: Copy,
    onSelect: () => act(navigator.clipboard.writeText(value), t("palette.copied")),
  });

  return (f) => {
    switch (f.kind) {
      case "contact": {
        const phone = f.item.phones[0]?.value;
        const email = f.item.emails[0]?.value;
        return shownActions([
          !!phone && callAction(t, phone),
          !!email && mailAction(t, email),
          !!phone && copy(phone),
          !!email && copy(email),
          shareEntry(t, sharedContact(f.item)),
        ]);
      }
      case "bill":
        return shownActions([
          f.item.status === "open" && {
            label: t("invoices.markPaid"),
            icon: Check,
            onSelect: () => act(pay.mutateAsync({ id: f.id }), t("invoices.paidToast")),
          },
          f.item.status === "paid" && {
            label: t("invoices.reopen"),
            icon: RotateCcw,
            onSelect: () => act(reopen.mutateAsync(f.id), t("palette.reopened")),
          },
        ]);
      case "shopping":
        return [
          {
            label: t(f.item.checked ? "palette.toBuy" : "palette.bought"),
            icon: f.item.checked ? Undo2 : Check,
            onSelect: () =>
              act(
                check.mutateAsync({ id: f.id, listId: f.item.list_id, checked: !f.item.checked }),
                t(f.item.checked ? "palette.isToBuy" : "palette.isBought", { name: f.title }),
              ),
          },
        ];
      case "todo": {
        const done = !!f.item.completed_at;
        return shownActions([
          (canEdit(f.spaceId ?? "") || f.item.assignee_id === me) && {
            label: t(done ? "todo.reopen" : "todo.complete"),
            icon: done ? Undo2 : Check,
            onSelect: () =>
              act(
                complete.mutateAsync({ id: f.id, done: !done }),
                t(done ? "palette.choreUndone" : "todo.completed", { name: f.title }),
              ),
          },
        ]);
      }
      case "todo_list":
        return [
          share.action({ kind: "todo_list", id: f.id, name: f.title, spaceId: f.item.space_id }),
        ];
      case "chore": {
        const done = f.item.done;
        const may = canTickChore(f.item, me, role === "owner" || role === "admin");
        return shownActions([
          may && {
            label: t(done ? "chores.undo" : "chores.done"),
            icon: done ? Undo2 : Check,
            onSelect: () =>
              act(
                tick.mutateAsync({ id: f.id, done: !done }),
                t(done ? "palette.choreUndone" : "palette.choreDone", { name: f.title }),
              ),
          },
        ]);
      }
      case "photo":
        return shownActions([
          download(f.item.filename, () => photo(f.id)),
          !f.item.awaiting_approval &&
            share.action({ kind: "photo", id: f.id, name: f.title, spaceId: f.item.space_id }),
        ]);
      case "document":
        return shownActions([
          download(f.item.filename, () => document(f.id)),
          !f.item.awaiting_approval &&
            share.action({
              kind: "document",
              id: f.id,
              name: f.title,
              spaceId: f.item.space_id,
              link: {
                documentId: f.id,
                name: f.title,
                editable: canEdit(f.item.space_id) && !f.item.imported,
              },
            }),
        ]);
      case "file":
        return [
          download(f.title, () => file.file(f.item.id)),
          shareEntry(t, sharedFile({ ...f.item, name: f.title })),
        ];
      default:
        return [];
    }
  };
}
