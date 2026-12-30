import {
  type Approval,
  type CalendarEvent,
  type ChildLink,
  type DocumentEntry,
  type EntryTarget,
  formatDate,
  formatMoney,
  type GuestAnswer,
  type InboxEntry,
  type InboxItem,
  type InboxKind,
  inboxDetails,
  inboxPlace,
  inboxTitle,
  localTimeZone,
  type MailInvitation,
  PHOTO_TYPES,
  type RewardWin,
  type SubscriptionSuggestion,
  useAcceptInboxItem,
  useAnswerCancelled,
  useAnswerEvent,
  useAnswerMailInvitation,
  useAppEnabled,
  useCreateDocumentEntry,
  useCreateSubscription,
  useDecideApproval,
  useDecideChildLink,
  useDecideChore,
  useDecideReward,
  useDecideVisitorPhotos,
  useDismissDocumentEntry,
  useIgnoreSubscription,
  useMe,
  useReadNotices,
  useRejectInboxItem,
  useRemoveSpaceMember,
  useRetryInboxItem,
  useSpaces,
  type WaitingEntry,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import {
  CalendarDays,
  CalendarX2,
  Check,
  CircleHelp,
  ExternalLink,
  FileText,
  Gift,
  ImageIcon,
  Images,
  Link2,
  ListChecks,
  LogOut,
  type LucideIcon,
  Pencil,
  Plus,
  Receipt,
  Repeat,
  RotateCcw,
  SquareCheckBig,
  Trash2,
  Users,
  Wallet,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { timeOf } from "@/apps/calendar/occurrence";
import { isReady } from "@/apps/documents/entries";
import { usePrize } from "@/components/prize";
import { KINDS as ITEM_LOOKS, isItemKind } from "@/components/share/kinds";
import { spaceLabel, useSpaceName } from "@/components/spaces";
import { errorMessage } from "@/lib/errors";

/** One answer to an entry: a button of its row and its panel, and a line of its menu. */
export interface Act {
  id: string;
  label: string;
  icon: LucideIcon;
  /** `done` is called once it is answered, when the entry leaves. */
  run: (done: () => void) => void;
  main?: boolean;
  /** It takes something away without asking: red like what refuses. */
  removes?: boolean;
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
export function eventWhen(
  ev: Pick<CalendarEvent, "all_day" | "starts_at" | "ends_at">,
  t: TFunction,
  locale: string,
): string {
  const day = formatDate(ev.all_day ? ev.starts_at.slice(0, 10) : ev.starts_at, locale);
  return ev.all_day
    ? `${day} · ${t("calendar.allDay")}`
    : `${day} · ${timeOf(ev.starts_at, locale)} – ${timeOf(ev.ends_at, locale)}`;
}

export const isImage = (item: InboxItem) => (PHOTO_TYPES as readonly string[]).includes(item.mime);

export type VisitorPhotos = Extract<InboxEntry["thing"], { kind: "visitor_photos" }>;
export type SharedThing = Extract<InboxEntry["thing"], { kind: "shared" }>;
export type TaskThing = Extract<InboxEntry["thing"], { kind: "task" }>;
export type WonThing = Extract<InboxEntry["thing"], { kind: "won" }>;
export type SpaceThing = Extract<InboxEntry["thing"], { kind: "space" }>;
export type PendingChore = Extract<InboxEntry["thing"], { kind: "chore" }>["chore"];

const ENTRY_ICONS: Record<EntryTarget, LucideIcon> = {
  bill: Receipt,
  expense: Wallet,
  subscription: Repeat,
  event: CalendarDays,
};

/** What a suggested entry is about, whatever app it is for. */
export function entryAbout(e: DocumentEntry): {
  title: string;
  date?: string | null;
  amount?: { minor: number; currency: string };
} {
  switch (e.target) {
    case "bill":
      return {
        title: e.payee,
        date: e.due_date,
        amount: { minor: e.amount_minor, currency: e.currency },
      };
    case "expense":
      return {
        title: e.payee ?? "",
        date: e.booked_on,
        amount: { minor: e.amount_minor, currency: e.currency },
      };
    case "subscription":
      return { title: e.name, amount: { minor: e.amount_minor, currency: e.currency } };
    case "event":
      return { title: e.title, date: e.date };
  }
}

/** The kind and the answers of every entry. A new kind of entry is a case here and in `Preview`. */
export function useDescribe(): (entry: InboxEntry) => Described {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const accept = useAcceptInboxItem();
  const reject = useRejectInboxItem();
  const retry = useRetryInboxItem();
  const answer = useAnswerEvent();
  const answerMail = useAnswerMailInvitation();
  const answerCancelled = useAnswerCancelled();
  const navigate = useNavigate();
  const me = useMe().data?.user.id;
  const spaces = useSpaces().data;
  const spaceName = useSpaceName();
  const read = useReadNotices();
  const leave = useRemoveSpaceMember();
  const decide = useDecideApproval();
  const decideLink = useDecideChildLink();
  const decideChore = useDecideChore();
  const decideReward = useDecideReward();
  const prizeOf = usePrize();
  const decidePhotos = useDecideVisitorPhotos();
  const addEntry = useCreateDocumentEntry();
  const ignoreEntry = useDismissDocumentEntry();
  const addSub = useCreateSubscription();
  const ignoreSub = useIgnoreSubscription();
  const on = {
    money: useAppEnabled("money"),
    photos: useAppEnabled("photos"),
    documents: useAppEnabled("documents"),
    rewards: useAppEnabled("rewards"),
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

  /** An answer that says what happened once it is given. */
  const says = (done: () => void, text: string) => ({
    onSuccess: () => {
      done();
      toast.success(text);
    },
    onError,
  });

  const mailInvitation = (i: MailInvitation): Described => {
    const name = i.organizer_name || i.organizer_email || "";
    const title = i.title || t("inbox.kinds.event");
    if (i.status === "cancelled")
      return {
        title,
        icon: CalendarX2,
        line: [t("inbox.cancelledEvent"), eventWhen(i, t, locale), name].filter(Boolean),
        acts: [
          {
            id: "remove",
            label: t("inbox.removeEvent"),
            icon: Trash2,
            main: true,
            removes: true,
            disabled: answerCancelled.isPending,
            run: (done) =>
              answerCancelled.mutate(
                { id: i.id, remove: true },
                says(done, t("inbox.eventRemoved")),
              ),
          },
          {
            id: "keep",
            label: t("inbox.keepEvent"),
            icon: Check,
            disabled: answerCancelled.isPending,
            run: (done) =>
              answerCancelled.mutate({ id: i.id, remove: false }, { onSuccess: done, onError }),
          },
        ],
      };
    const reply = (value: GuestAnswer) => (done: () => void) =>
      answerMail.mutate(
        { id: i.id, answer: value },
        {
          onSuccess: ({ told }) => {
            done();
            const text = t(`inbox.answered.${value}`);
            if (told) toast.success(text);
            else toast.warning(text, { description: t("inbox.notTold") });
          },
          onError,
        },
      );
    return {
      title,
      icon: CalendarDays,
      line: [
        t(i.event_id ? "inbox.changedEvent" : "inbox.kinds.mail_invitation"),
        eventWhen(i, t, locale),
        name,
      ].filter(Boolean),
      acts: [
        {
          id: "accept",
          label: t("inbox.accept"),
          icon: Check,
          main: true,
          disabled: answerMail.isPending,
          run: reply("accepted"),
        },
        {
          id: "maybe",
          label: t("inbox.maybe"),
          icon: CircleHelp,
          minor: true,
          disabled: answerMail.isPending,
          run: reply("tentative"),
        },
        {
          id: "decline",
          label: t("inbox.decline"),
          icon: X,
          disabled: answerMail.isPending,
          refuses: {
            title: t("inbox.declineTitle", { title }),
            body: [
              i.event_id ? t("inbox.declineRemoves") : "",
              !i.can_tell
                ? t("inbox.notTold")
                : name
                  ? t("inbox.declineBody", { name })
                  : t("inbox.declineBodyUnnamed"),
            ]
              .filter(Boolean)
              .join(" "),
          },
          run: reply("declined"),
        },
      ],
    };
  };

  /** What a child asks: agreed, or kept to themselves. */
  const asks = (
    title: string,
    name: string,
    pending: boolean,
    run: (approve: boolean, done: () => void) => void,
  ): Act[] => [
    {
      id: "share",
      label: t("approvals.share"),
      icon: Check,
      main: true,
      disabled: pending,
      run: (done) => run(true, done),
    },
    {
      id: "keep",
      label: t("approvals.keep"),
      icon: X,
      disabled: pending,
      refuses: { title: t("inbox.keepTitle", { title }), body: t("inbox.keepBody", { name }) },
      run: (done) => run(false, done),
    },
  ];

  const approval = (a: Approval): Described => ({
    title: a.title,
    icon: a.kind === "photo" ? ImageIcon : FileText,
    line: [
      t("inbox.asksToShare", { name: a.owner_name }),
      a.space_name || t("spaces.family"),
      formatDate(a.requested_at, locale),
    ],
    acts: asks(a.title, a.owner_name, decide.isPending, (approve, done) =>
      decide.mutate(
        { kind: a.kind, id: a.id, approve },
        says(done, approve ? t("inbox.sharedNow") : t("approvals.kept", { name: a.owner_name })),
      ),
    ),
  });

  const link = (l: ChildLink): Described => ({
    title: l.name,
    icon: Link2,
    line: [t("inbox.asksForLink", { name: l.owner_name }), formatDate(l.created_at, locale)],
    acts: asks(l.name, l.owner_name, decideLink.isPending, (approve, done) =>
      decideLink.mutate(
        { of: l.of, id: l.id, approve },
        says(done, approve ? t("inbox.linkWorks") : t("inbox.linkRefused")),
      ),
    ),
  });

  const chore = (c: PendingChore): Described => ({
    title: c.title,
    icon: ListChecks,
    line: [t("inbox.didChore", { name: c.done_by_name }), formatDate(c.created_at, locale)],
    amount: (on.rewards && prizeOf(c.reward_minor, c.reward_prize)) || undefined,
    acts: [
      {
        id: "approve",
        label: t("inbox.approve"),
        icon: Check,
        main: true,
        disabled: decideChore.isPending,
        run: (done) =>
          decideChore.mutate(
            { completionId: c.completion_id, approve: true },
            says(done, t("inbox.choreApproved")),
          ),
      },
      {
        id: "reject",
        label: t("inbox.reject"),
        icon: X,
        disabled: decideChore.isPending,
        refuses: {
          title: t("inbox.choreRejectTitle", { title: c.title }),
          body: t("inbox.choreRejectBody", { name: c.done_by_name }),
        },
        run: (done) =>
          decideChore.mutate(
            { completionId: c.completion_id, approve: false },
            says(done, t("inbox.choreRejected")),
          ),
      },
    ],
  });

  const reward = (w: RewardWin): Described => ({
    title: w.title,
    icon: Gift,
    line: [t("inbox.didChore", { name: w.user_name }), formatDate(w.created_at, locale)],
    amount: prizeOf(w.amount_minor, w.prize),
    acts: [
      {
        id: "approve",
        label: t("inbox.approve"),
        icon: Check,
        main: true,
        disabled: decideReward.isPending,
        run: (done) =>
          decideReward.mutate({ id: w.id, approve: true }, says(done, t("inbox.rewardApproved"))),
      },
      {
        id: "reject",
        label: t("inbox.reject"),
        icon: X,
        disabled: decideReward.isPending,
        refuses: {
          title: t("inbox.rewardRejectTitle", { title: w.title }),
          body: t("inbox.rewardRejectBody", { name: w.user_name }),
        },
        run: (done) =>
          decideReward.mutate({ id: w.id, approve: false }, says(done, t("inbox.rewardRejected"))),
      },
    ],
  });

  const visitors = (v: VisitorPhotos): Described => {
    const count = v.photos.length;
    const ids = v.photos.map((p) => p.id);
    const answerAll = (accept: boolean) => (done: () => void) =>
      decidePhotos.mutate(
        { ids, accept },
        says(done, t(accept ? "visitors.accepted" : "visitors.declined", { count })),
      );
    return {
      title: t("inbox.visitorPhotos", { count, album: v.album_name }),
      icon: Images,
      line: [
        v.visitor_name ? t("visitors.from", { name: v.visitor_name }) : t("visitors.unnamed"),
        formatDate(v.photos[count - 1]?.created_at ?? "", locale),
      ],
      acts: [
        {
          id: "accept",
          label: t(count > 1 ? "visitors.acceptAll" : "visitors.accept"),
          icon: Check,
          main: true,
          disabled: decidePhotos.isPending,
          run: answerAll(true),
        },
        {
          id: "reject",
          label: t(count > 1 ? "visitors.declineAll" : "visitors.decline"),
          icon: X,
          disabled: decidePhotos.isPending,
          refuses: {
            title: t("visitors.declineConfirm", { count }),
            body: t("visitors.declineConfirmHint"),
          },
          run: answerAll(false),
        },
      ],
    };
  };

  /** Something to know, with nothing to decide: opening it is having read it. */
  const told = (notices: string[], open: () => void): Act[] => [
    {
      id: "open",
      label: t("inbox.open"),
      icon: ExternalLink,
      main: true,
      run: () => {
        read.mutate(notices);
        open();
      },
    },
    {
      id: "read",
      label: t("inbox.gotIt"),
      icon: Check,
      disabled: read.isPending,
      run: (done) => read.mutate(notices, { onSuccess: done, onError }),
    },
  ];

  const shared = (s: SharedThing): Described => {
    const [first] = s.items;
    const kind = first && isItemKind(first.kind) ? first.kind : "file";
    const look = ITEM_LOOKS[kind];
    const count = s.items.length;
    const where = spaces?.find((x) => x.id === s.space_id);
    return {
      title: count === 1 && first ? first.name : `${t(`shared.kinds.${kind}`)} (${count})`,
      icon: look.icon,
      line: [t("inbox.sharedBy", { name: s.by_name }), where ? spaceName(where) : ""].filter(
        Boolean,
      ),
      acts: told(s.notices, () => {
        // Several: their page, where the latest ones are first.
        const search = count === 1 && first ? look.search?.(first) : undefined;
        void navigate({ to: look.to, search });
      }),
    };
  };

  const space = (s: SpaceThing): Described => {
    const title = spaceLabel(s.space);
    return {
      title,
      icon: Users,
      line: [t("inbox.addedBy", { name: s.by_name }), t("inbox.kinds.space")],
      acts: [
        ...told(s.notices, () => void navigate({ to: "/files", search: { path: s.space.folder } })),
        {
          id: "leave",
          label: t("inbox.leave"),
          icon: LogOut,
          minor: true,
          disabled: leave.isPending,
          refuses: { title: t("inbox.leaveTitle", { title }), body: t("inbox.leaveBody") },
          run: (done) =>
            leave.mutate({ id: s.space.id, userId: me ?? "" }, says(done, t("inbox.left"))),
        },
      ],
    };
  };

  const task = ({ task: it, by_name, notices }: TaskThing): Described => ({
    title: it.title,
    icon: SquareCheckBig,
    line: [
      t("inbox.givenBy", { name: by_name }),
      it.list_name,
      it.due_date ? t("inbox.dueOn", { date: formatDate(it.due_date, locale) }) : "",
    ].filter(Boolean),
    acts: told(notices, () => void navigate({ to: "/todo", search: { open: it.id } })),
  });

  const won = ({ win: w, by_name, notices }: WonThing): Described => ({
    title: t("inbox.youWon", { prize: prizeOf(w.amount_minor, w.prize) }),
    icon: Gift,
    line: [w.title, t("inbox.agreedBy", { name: by_name })],
    acts: told(notices, () => void navigate({ to: "/rewards" })),
  });

  /** Add it, or ignore it for good. */
  const suggests = (title: string, ignore: Act["run"], pending: boolean, first: Act[]): Act[] => [
    ...first,
    {
      id: "ignore",
      label: t("inbox.ignore"),
      icon: X,
      disabled: pending,
      refuses: { title: t("inbox.ignoreTitle", { title }), body: t("inbox.ignoreBody") },
      run: ignore,
    },
  ];

  const suggestion = (s: WaitingEntry): Described => {
    const { entry } = s;
    const about = entryAbout(entry);
    const title = about.title || s.document_title;
    const pending = addEntry.isPending || ignoreEntry.isPending;
    const ready = isReady(entry);
    return {
      title,
      icon: ENTRY_ICONS[entry.target],
      line: [
        t(`docs.entries.create.${entry.target}`),
        s.document_title,
        about.date ? formatDate(about.date, locale) : "",
      ].filter(Boolean),
      amount: about.amount
        ? formatMoney(about.amount.minor, about.amount.currency, locale)
        : undefined,
      acts: suggests(
        title,
        (done) =>
          ignoreEntry.mutate(
            { documentId: s.document_id, target: entry.target, key: entry.key || undefined },
            says(done, t("inbox.ignored")),
          ),
        pending,
        [
          ...(ready
            ? [
                {
                  id: "add",
                  label: t("inbox.add"),
                  icon: Plus,
                  main: true,
                  disabled: pending,
                  run: (done: () => void) =>
                    addEntry.mutate(
                      {
                        documentId: s.document_id,
                        entry: entry.target === "event" ? { ...entry, tz: localTimeZone() } : entry,
                      },
                      says(done, t(`docs.entries.created.${entry.target}`)),
                    ),
                },
              ]
            : []),
          {
            // The document has the fields to complete it, such as the account of an expense.
            id: "open",
            label: t("inbox.openDocument"),
            icon: ExternalLink,
            main: !ready,
            minor: ready,
            run: () => void navigate({ to: "/documents", search: { open: s.document_id } }),
          },
        ],
      ),
    };
  };

  const subscription = (s: SubscriptionSuggestion): Described => ({
    title: s.name,
    icon: Repeat,
    line: [t("docs.entries.create.subscription"), t("inbox.seenTimes", { count: s.occurrences })],
    amount: formatMoney(s.amount_minor, s.currency, locale),
    acts: suggests(
      s.name,
      (done) =>
        ignoreSub.mutate({ name: s.name, currency: s.currency }, says(done, t("inbox.ignored"))),
      addSub.isPending || ignoreSub.isPending,
      [
        {
          id: "add",
          label: t("inbox.add"),
          icon: Plus,
          main: true,
          disabled: addSub.isPending,
          run: (done) =>
            addSub.mutate(
              {
                name: s.name,
                amount_minor: s.amount_minor,
                currency: s.currency,
                interval: s.interval,
                anchor_date: s.anchor_date,
              },
              says(done, t("docs.entries.created.subscription")),
            ),
        },
      ],
    ),
  });

  return ({ thing }) => {
    switch (thing.kind) {
      case "document":
        return document(thing.item);
      case "event":
        return event(thing.event);
      case "mail_invitation":
        return mailInvitation(thing.invitation);
      case "approval":
        return approval(thing.approval);
      case "link":
        return link(thing.link);
      case "chore":
        return chore(thing.chore);
      case "reward":
        return reward(thing.win);
      case "won":
        return won(thing);
      case "visitor_photos":
        return visitors(thing);
      case "shared":
        return shared(thing);
      case "space":
        return space(thing);
      case "task":
        return task(thing);
      case "document_entry":
        return suggestion(thing.suggestion);
      case "subscription":
        return subscription(thing.suggestion);
    }
  };
}

/** What the filter offers: kinds a member thinks of as one thing are together. */
export type InboxGroup =
  | "document"
  | "event"
  | "request"
  | "chore"
  | "reward"
  | "visitors"
  | "shared"
  | "space"
  | "task"
  | "suggestion";
export const GROUPS: InboxGroup[] = [
  "document",
  "event",
  "request",
  "chore",
  "reward",
  "visitors",
  "shared",
  "space",
  "task",
  "suggestion",
];
const GROUP_OF: Record<InboxKind, InboxGroup> = {
  document: "document",
  event: "event",
  mail_invitation: "event",
  approval: "request",
  link: "request",
  chore: "chore",
  reward: "reward",
  won: "reward",
  visitor_photos: "visitors",
  shared: "shared",
  space: "space",
  task: "task",
  document_entry: "suggestion",
  subscription: "suggestion",
};
export const groupOf = (entry: InboxEntry) => GROUP_OF[entry.thing.kind];
