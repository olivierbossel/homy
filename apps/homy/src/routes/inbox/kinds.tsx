import {
  type CalendarEvent,
  formatDate,
  formatMoney,
  type GuestAnswer,
  type InboxEntry,
  type InboxItem,
  type InboxKind,
  inboxDetails,
  inboxPlace,
  inboxTitle,
  PHOTO_TYPES,
  useAcceptInboxItem,
  useAnswerEvent,
  useAppEnabled,
  useRejectInboxItem,
  useRetryInboxItem,
} from "@homy/core";
import type { TFunction } from "i18next";
import {
  CalendarDays,
  Check,
  CircleHelp,
  FileText,
  ImageIcon,
  type LucideIcon,
  Pencil,
  Receipt,
  RotateCcw,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { timeOf } from "@/apps/calendar/occurrence";
import { errorMessage } from "@/lib/errors";

/** One answer to an entry: a button of its row and its panel, and a line of its menu. */
export interface Act {
  id: string;
  label: string;
  icon: LucideIcon;
  /** `done` is called once it is answered, when the entry leaves. */
  run: (done: () => void) => void;
  main?: boolean;
  /** It refuses something: last, and asked first. */
  refuses?: { title: string; body: string };
  /** Left to the panel and the menu where a row is narrow. */
  minor?: boolean;
  /** Opens something instead of answering. */
  opens?: "edit";
  disabled?: boolean;
}

/** What the list and the panel show of an entry, whatever its kind. */
export interface Described {
  title: string;
  icon: LucideIcon;
  /** The parts of the line under the title. */
  line: string[];
  amount?: string;
  acts: Act[];
}

/** When an event is, in one line. */
export function eventWhen(ev: CalendarEvent, t: TFunction, locale: string): string {
  const day = formatDate(ev.all_day ? ev.starts_at.slice(0, 10) : ev.starts_at, locale);
  return ev.all_day
    ? `${day} · ${t("calendar.allDay")}`
    : `${day} · ${timeOf(ev.starts_at, locale)} – ${timeOf(ev.ends_at, locale)}`;
}

export const isImage = (item: InboxItem) => (PHOTO_TYPES as readonly string[]).includes(item.mime);

/** The kind and the answers of every entry. A new kind of entry is a case here and in `Preview`. */
export function useDescribe(): (entry: InboxEntry) => Described {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const accept = useAcceptInboxItem();
  const reject = useRejectInboxItem();
  const retry = useRetryInboxItem();
  const answer = useAnswerEvent();
  const on = {
    money: useAppEnabled("money"),
    photos: useAppEnabled("photos"),
    documents: useAppEnabled("documents"),
  };
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  const document = (item: InboxItem): Described => {
    const d = inboxDetails(item);
    const title = inboxTitle(item);
    const place = item.edits?.target ?? inboxPlace(d, isImage(item), on);
    const read = item.status !== "processing";
    const state =
      item.status === "review"
        ? item.extraction || item.edits
          ? t(`kinds.${d.kind}`)
          : t("inbox.unknown")
        : t(`inbox.${item.status}`);
    const source =
      item.source === "agent"
        ? t("inbox.fromAgent")
        : item.source === "email"
          ? t("inbox.fromEmail")
          : t("inbox.fromApp");
    return {
      title,
      icon: d.kind === "photo" ? ImageIcon : d.kind === "invoice" ? Receipt : FileText,
      line: [
        state,
        item.extraction?.issuer?.trim() || d.payee || source,
        formatDate(d.date || item.created_at, locale),
      ],
      amount: d.amountMinor ? formatMoney(d.amountMinor, d.currency, locale) : undefined,
      acts: [
        ...(read && item.status !== "failed"
          ? [
              {
                id: "accept",
                label: t("inbox.accept"),
                icon: Check,
                main: true,
                disabled: !place || accept.isPending,
                run: (done: () => void) =>
                  accept.mutate(
                    { id: item.id },
                    {
                      onSuccess: (filed) => {
                        done();
                        toast.success(t(`inbox.accepted.${filed.filed_as ?? "document"}`));
                      },
                      onError,
                    },
                  ),
              },
            ]
          : []),
        ...(item.status === "failed" || (read && item.error)
          ? [
              {
                id: "retry",
                label: t("inbox.retry"),
                icon: RotateCcw,
                minor: item.status !== "failed",
                disabled: retry.isPending,
                run: () => retry.mutate(item.id, { onError }),
              },
            ]
          : []),
        ...(read
          ? [
              {
                id: "edit",
                label: t("inbox.edit"),
                icon: Pencil,
                minor: true,
                opens: "edit" as const,
                run: () => {},
              },
            ]
          : []),
        {
          id: "reject",
          label: t("inbox.reject"),
          icon: X,
          refuses: { title: t("inbox.rejectTitle", { title }), body: t("inbox.rejectBody") },
          run: (done) =>
            reject.mutate(item.id, {
              onSuccess: () => {
                done();
                toast.success(t("inbox.rejected"));
              },
              onError,
            }),
        },
      ],
    };
  };

  const event = (ev: CalendarEvent): Described => {
    const name = ev.organizer_name || ev.organizer_email || "";
    const reply = (value: GuestAnswer) => (done: () => void) =>
      answer.mutate(
        { id: ev.id, answer: value },
        {
          onSuccess: () => {
            done();
            toast.success(t(`inbox.answered.${value}`));
          },
          onError,
        },
      );
    return {
      title: ev.title,
      icon: CalendarDays,
      line: [t("inbox.kinds.event"), eventWhen(ev, t, locale), name].filter(Boolean),
      acts: [
        {
          id: "accept",
          label: t("inbox.accept"),
          icon: Check,
          main: true,
          disabled: answer.isPending,
          run: reply("accepted"),
        },
        {
          id: "maybe",
          label: t("inbox.maybe"),
          icon: CircleHelp,
          minor: true,
          disabled: answer.isPending,
          run: reply("tentative"),
        },
        {
          id: "decline",
          label: t("inbox.decline"),
          icon: X,
          refuses: {
            title: t("inbox.declineTitle", { title: ev.title }),
            body: name ? t("inbox.declineBody", { name }) : t("inbox.declineBodyUnnamed"),
          },
          run: reply("declined"),
        },
      ],
    };
  };

  return ({ thing }) => {
    switch (thing.kind) {
      case "document":
        return document(thing.item);
      case "event":
        return event(thing.event);
    }
  };
}

/** The order of the kinds in the filter. */
export const KINDS: InboxKind[] = ["document", "event"];
