import {
  type Approval,
  type CalendarEvent,
  type ChildLink,
  formatDate,
  formatMoney,
  type InboxEntry,
  type InboxItem,
  inboxDetails,
  type MailInvitation,
  type RewardWin,
  type SubscriptionSuggestion,
  useAppEnabled,
  useDocument,
  useDocumentFile,
  useInboxFile,
  usePhotoImage,
  useSpaces,
  type WaitingEntry,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { placeUrl } from "@/apps/calendar/occurrence";
import { VisitorPhotosList } from "@/apps/photos/visitor-photos";
import { FilePreview } from "@/components/file-preview";
import { Fact, Facts, InfoHeader } from "@/components/item-info";
import { usePrize } from "@/components/prize";
import { isItemKind, KINDS } from "@/components/share/kinds";
import { useAudience, useSpaceName } from "@/components/spaces";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { useMedia } from "@/lib/media";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";
import { openLink } from "@/platform/open-link";
import {
  type Act,
  type Described,
  entryAbout,
  eventWhen,
  type PendingChore,
  type SharedThing,
  type SpaceThing,
  type TaskThing,
} from "./kinds";
import { ActButtons, rowId, Score, useScoreReasons } from "./row";

interface Shown {
  entry: InboxEntry;
  shown: Described;
}

/** The open entry: beside the list where there is room, else in a drawer. */
export function InboxPanel({
  open,
  onAct,
  onClose,
}: {
  open: Shown | null;
  onAct: (entry: InboxEntry, act: Act) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const beside = useMedia("(min-width: 72rem)");
  const { value: kept, leaving } = useLeaving((beside && open) || null);
  const drawer = beside ? null : open;
  return (
    <>
      {kept && (
        <aside
          aria-label={t("inbox.preview")}
          data-leaving={leaving || undefined}
          inert={leaving}
          className={cn(
            "makes-room shrink-0 self-stretch overflow-x-clip",
            leaving ? "w-0" : "w-108 motion-safe:starting:w-0",
          )}
        >
          <div className="panel side-panel moves-with-bar ml-4 grid w-104 content-start gap-5 p-5">
            <InfoHeader
              title={kept.shown.title}
              closeLabel={t("inbox.closePreview")}
              onClose={() => {
                onClose();
                document.getElementById(rowId(kept.entry.id))?.focus({ preventScroll: true });
              }}
            />
            <Body {...kept} onAct={(a) => onAct(kept.entry, a)} />
          </div>
        </aside>
      )}
      <Sheet open={!!drawer} onOpenChange={(o) => !o && onClose()}>
        <SheetContent side="right" className="overflow-y-auto">
          {drawer && (
            <>
              <SheetHeader>
                <SheetTitle className="pr-10 break-words">{drawer.shown.title}</SheetTitle>
                <SheetDescription className="sr-only">{t("inbox.preview")}</SheetDescription>
              </SheetHeader>
              <div className="grid grid-cols-[minmax(0,1fr)] gap-5 px-6 pb-6">
                <Body {...drawer} onAct={(a) => onAct(drawer.entry, a)} />
              </div>
            </>
          )}
        </SheetContent>
      </Sheet>
    </>
  );
}

function Body({ entry, shown, onAct }: Shown & { onAct: (act: Act) => void }) {
  return (
    <>
      <ActButtons acts={shown.acts} title={shown.title} onAct={onAct} />
      <Preview entry={entry} />
    </>
  );
}

function Preview({ entry }: { entry: InboxEntry }) {
  const { thing } = entry;
  switch (thing.kind) {
    case "document":
      return <DocumentPreview key={entry.id} item={thing.item} />;
    case "event":
      return <EventPreview event={thing.event} />;
    case "mail_invitation":
      return (
        <>
          <EventPreview event={thing.invitation} />
          <MailInvitationNote invitation={thing.invitation} />
        </>
      );
    case "approval":
      return thing.approval.kind === "photo" ? (
        <ApprovalPhoto id={thing.approval.id} approval={thing.approval} />
      ) : (
        <ApprovalDocument id={thing.approval.id} approval={thing.approval} />
      );
    case "link":
      return <LinkPreview link={thing.link} />;
    case "chore":
      return <ChorePreview chore={thing.chore} />;
    case "reward":
      return <RewardPreview win={thing.win} />;
    case "won":
      return <RewardPreview win={thing.win} agreedBy={thing.by_name} />;
    case "visitor_photos":
      return <VisitorPhotosList items={thing.photos} />;
    case "shared":
      return <SharedPreview thing={thing} />;
    case "space":
      return <SpacePreview thing={thing} />;
    case "task":
      return <TaskPreview thing={thing} />;
    case "document_entry":
      return <EntryPreview suggestion={thing.suggestion} />;
    case "subscription":
      return <SubscriptionPreview suggestion={thing.suggestion} />;
  }
}

function DocumentPreview({ item }: { item: InboxItem }) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const file = useInboxFile(item.id);
  const d = inboxDetails(item);
  const x = item.extraction;
  const source =
    item.source === "agent"
      ? t("inbox.fromAgent")
      : item.source === "email"
        ? t("inbox.fromEmail")
        : t("inbox.fromApp");
  const reasons = useScoreReasons()(item);
  const known = !!x || !!item.edits;
  return (
    <>
      <FilePreview
        blob={file.data}
        mime={item.mime}
        name={item.filename}
        className="h-80 max-h-80"
      />
      {item.status === "processing" && (
        <p className="text-sm text-muted-foreground">{t("inbox.processing")}</p>
      )}
      {item.error && (
        <p className="rounded-2xl bg-destructive/10 p-3 text-sm text-destructive">{item.error}</p>
      )}
      {item.status === "review" && !known && !item.error && (
        <p className="text-sm text-muted-foreground">{t("inbox.noAi")}</p>
      )}
      {x?.summary && <p className="text-sm">{x.summary}</p>}
      <Facts>
        {(x || item.status === "review") && (
          <Fact label={t("inbox.confidence")}>
            <Score item={item} />
            {/* Said in words here too: a phone and a keyboard have no tooltip. */}
            {x &&
              reasons.map((r) => (
                <span key={r} className="mt-1 block text-muted-foreground">
                  {r}
                </span>
              ))}
          </Fact>
        )}
        {known && <Fact label={t("docs.kind")}>{t(`kinds.${d.kind}`)}</Fact>}
        {d.date && <Fact label={t("docs.date")}>{formatDate(d.date, locale)}</Fact>}
        {d.amountMinor ? (
          <Fact label={t("inbox.amount")}>
            <span className="tabular-nums">{formatMoney(d.amountMinor, d.currency, locale)}</span>
          </Fact>
        ) : null}
        {d.payee && <Fact label={t("inbox.payee")}>{d.payee}</Fact>}
        {d.dueDate && <Fact label={t("inbox.due")}>{formatDate(d.dueDate, locale)}</Fact>}
        {d.reference && (
          <Fact label={t("inbox.reference")}>
            <span className="font-mono text-xs break-all">{d.reference}</span>
          </Fact>
        )}
        {d.tags.length > 0 && (
          <Fact label={t("docs.tags")}>{d.tags.map((tag) => `#${tag}`).join(" ")}</Fact>
        )}
        <Fact label={t("inbox.source")}>
          {source} · {formatDate(item.created_at, locale)}
          {item.note && <span className="block text-muted-foreground">{item.note}</span>}
        </Fact>
        <Fact label={t("docs.file")}>{item.filename}</Fact>
      </Facts>
    </>
  );
}

/** What answering does, for an invitation that came by email. */
function MailInvitationNote({ invitation: i }: { invitation: MailInvitation }) {
  const { t } = useTranslation();
  const text =
    i.status === "cancelled"
      ? t("inbox.cancelledHint")
      : i.can_tell
        ? t("inbox.toldFrom", { address: i.invited_as })
        : t("inbox.notTold");
  return <p className="text-sm text-muted-foreground">{text}</p>;
}

function EventPreview({
  event,
}: {
  event: Pick<
    CalendarEvent,
    | "all_day"
    | "starts_at"
    | "ends_at"
    | "location"
    | "notes"
    | "organizer_name"
    | "organizer_email"
  >;
}) {
  const { t, i18n } = useTranslation();
  const place = placeUrl(event.location);
  const name = event.organizer_name || event.organizer_email;
  return (
    <Facts>
      <Fact label={t("inbox.when")}>{eventWhen(event, t, i18n.language)}</Fact>
      {event.location && (
        <Fact label={t("calendar.location")}>
          {place ? (
            <a
              href={place.url}
              target="_blank"
              rel="noreferrer noopener"
              className="underline-offset-4 hover:underline"
              onClick={(e) => {
                e.preventDefault();
                void openLink(place.url);
              }}
            >
              {event.location}
            </a>
          ) : (
            event.location
          )}
        </Fact>
      )}
      {name && <Fact label={t("inbox.invitedBy")}>{name}</Fact>}
      {event.notes && (
        <Fact label={t("docs.notes")}>
          <span className="whitespace-pre-wrap">{event.notes}</span>
        </Fact>
      )}
    </Facts>
  );
}

function ApprovalPhoto({ id, approval }: { id: string; approval: Approval }) {
  const image = usePhotoImage(id, false);
  return (
    <>
      <FilePreview
        blob={image.data}
        mime={image.data?.type || "image/jpeg"}
        name={approval.title}
        className="h-80 max-h-80"
      />
      <ApprovalFacts approval={approval} />
    </>
  );
}

function ApprovalDocument({ id, approval }: { id: string; approval: Approval }) {
  const file = useDocumentFile(id);
  const mime = useDocument(id).data?.mime;
  return (
    <>
      {mime && (
        <FilePreview blob={file.data} mime={mime} name={approval.title} className="h-80 max-h-80" />
      )}
      <ApprovalFacts approval={approval} />
    </>
  );
}

function ApprovalFacts({ approval }: { approval: Approval }) {
  const { t, i18n } = useTranslation();
  return (
    <Facts>
      <Fact label={t("inbox.askedBy")}>{approval.owner_name}</Fact>
      <Fact label={t("inbox.shareTo")}>{approval.space_name || t("spaces.family")}</Fact>
      <Fact label={t("inbox.when")}>{formatDate(approval.requested_at, i18n.language)}</Fact>
    </Facts>
  );
}

function LinkPreview({ link }: { link: ChildLink }) {
  const { t, i18n } = useTranslation();
  return (
    <>
      <p className="text-sm text-muted-foreground">{t("inbox.linkHint")}</p>
      <Facts>
        <Fact label={t("inbox.askedBy")}>{link.owner_name}</Fact>
        <Fact label={t("inbox.linkOf")}>{t(`inbox.linksOf.${link.of}`)}</Fact>
        <Fact label={t("inbox.visitorsMay")}>
          {t(link.allow_edit ? "inbox.mayEdit" : "inbox.mayView")}
        </Fact>
        <Fact label={t("inbox.password")}>{t(link.has_password ? "inbox.yes" : "inbox.no")}</Fact>
        <Fact label={t("inbox.ends")}>
          {link.expires_at ? formatDate(link.expires_at, i18n.language) : t("inbox.never")}
        </Fact>
      </Facts>
    </>
  );
}

function ChorePreview({ chore }: { chore: PendingChore }) {
  const { t, i18n } = useTranslation();
  const rewards = useAppEnabled("rewards");
  const prize = usePrize()(chore.reward_minor, chore.reward_prize);
  return (
    <Facts>
      <Fact label={t("inbox.doneBy")}>{chore.done_by_name}</Fact>
      <Fact label={t("inbox.when")}>{formatDate(chore.created_at, i18n.language)}</Fact>
      {rewards && prize && (
        <Fact label={t("inbox.reward")}>
          <span className="tabular-nums">{prize}</span>
        </Fact>
      )}
    </Facts>
  );
}

function RewardPreview({ win, agreedBy }: { win: RewardWin; agreedBy?: string }) {
  const { t, i18n } = useTranslation();
  return (
    <Facts>
      <Fact label={t("inbox.reward")}>
        <span className="tabular-nums">{usePrize()(win.amount_minor, win.prize)}</span>
      </Fact>
      <Fact label={t("rewards.kind")}>{win.title}</Fact>
      <Fact label={agreedBy ? t("inbox.agreedByLabel") : t("inbox.doneBy")}>
        {agreedBy ?? win.user_name}
      </Fact>
      <Fact label={t("inbox.when")}>{formatDate(win.created_at, i18n.language)}</Fact>
    </Facts>
  );
}

function EntryPreview({ suggestion }: { suggestion: WaitingEntry }) {
  const { t, i18n } = useTranslation();
  const { entry } = suggestion;
  const about = entryAbout(entry);
  return (
    <>
      <p className="text-sm text-muted-foreground">{t("inbox.suggestionHint")}</p>
      <Facts>
        <Fact label={t("inbox.document")}>{suggestion.document_title}</Fact>
        {about.amount && (
          <Fact label={t("inbox.amount")}>
            <span className="tabular-nums">
              {formatMoney(about.amount.minor, about.amount.currency, i18n.language)}
            </span>
          </Fact>
        )}
        {entry.target === "subscription" && (
          <Fact label={t("docs.entries.interval")}>{t(`subs.everyOne.${entry.interval}`)}</Fact>
        )}
        {about.date && (
          <Fact label={t(entry.target === "bill" ? "inbox.due" : "inbox.when")}>
            {formatDate(about.date, i18n.language)}
            {entry.target === "event" && entry.time ? ` · ${entry.time}` : ""}
          </Fact>
        )}
        {entry.target === "event" && entry.location && (
          <Fact label={t("calendar.location")}>{entry.location}</Fact>
        )}
        {entry.target === "expense" && entry.matched && (
          <Fact label={t("inbox.matches")}>
            {entry.matched.payee} · {entry.matched.account}
          </Fact>
        )}
      </Facts>
    </>
  );
}

function SubscriptionPreview({ suggestion: s }: { suggestion: SubscriptionSuggestion }) {
  const { t, i18n } = useTranslation();
  return (
    <>
      <p className="text-sm text-muted-foreground">{t("inbox.subscriptionHint")}</p>
      <Facts>
        <Fact label={t("inbox.amount")}>
          <span className="tabular-nums">
            {formatMoney(s.amount_minor, s.currency, i18n.language)}
          </span>
        </Fact>
        <Fact label={t("docs.entries.interval")}>{t(`subs.everyOne.${s.interval}`)}</Fact>
        <Fact label={t("inbox.lastPaid")}>{formatDate(s.anchor_date, i18n.language)}</Fact>
      </Facts>
    </>
  );
}

function SharedPreview({ thing }: { thing: SharedThing }) {
  const { t } = useTranslation();
  const spaces = useSpaces().data;
  const name = useSpaceName();
  const audience = useAudience();
  const space = spaces?.find((s) => s.id === thing.space_id);
  return (
    <>
      <Facts>
        <Fact label={t("inbox.sharedByLabel")}>{thing.by_name}</Fact>
        {space && (
          <Fact label={t("shared.who")}>
            {name(space)}
            <span className="block text-muted-foreground">{audience(space)}</span>
          </Fact>
        )}
      </Facts>
      {thing.items.length > 1 && (
        <ul className="-mx-2 grid" data-arrow-nav="rows">
          {thing.items.map((item) => {
            const look = KINDS[isItemKind(item.kind) ? item.kind : "file"];
            return (
              <li key={item.id}>
                <Link
                  to={look.to}
                  search={look.search?.(item)}
                  className="flex min-h-(--control) items-center gap-3 rounded-row px-2 py-2 text-sm hover:bg-accent/60"
                >
                  <look.icon className="size-4 shrink-0 text-muted-foreground" aria-hidden />
                  <span className="truncate">{item.name}</span>
                </Link>
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}

function TaskPreview({ thing: { task, by_name } }: { thing: TaskThing }) {
  const { t, i18n } = useTranslation();
  return (
    <Facts>
      <Fact label={t("inbox.givenByLabel")}>{by_name}</Fact>
      <Fact label={t("inbox.taskList")}>{task.list_name}</Fact>
      {task.due_date && (
        <Fact label={t("inbox.taskDue")}>{formatDate(task.due_date, i18n.language)}</Fact>
      )}
      {task.description && (
        <Fact label={t("docs.notes")}>
          <span className="whitespace-pre-wrap">{task.description}</span>
        </Fact>
      )}
    </Facts>
  );
}

function SpacePreview({ thing }: { thing: SpaceThing }) {
  const { t } = useTranslation();
  return (
    <>
      <p className="text-sm text-muted-foreground">{t("inbox.spaceHint")}</p>
      <Facts>
        <Fact label={t("inbox.addedByLabel")}>{thing.by_name}</Fact>
        <Fact label={t("inbox.members")}>{thing.space.members.map((m) => m.name).join(", ")}</Fact>
        <Fact label={t("inbox.youMay")}>
          {t(thing.space.role === "read" ? "inbox.mayView" : "inbox.mayEdit")}
        </Fact>
      </Facts>
    </>
  );
}
