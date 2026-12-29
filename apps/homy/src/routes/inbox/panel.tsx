import {
  type CalendarEvent,
  formatDate,
  formatMoney,
  type InboxEntry,
  type InboxItem,
  inboxDetails,
  useInboxFile,
} from "@homy/core";
import { useTranslation } from "react-i18next";
import { placeUrl } from "@/apps/calendar/occurrence";
import { FilePreview } from "@/components/file-preview";
import { Fact, Facts, InfoHeader } from "@/components/item-info";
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
import { type Act, type Described, eventWhen } from "./kinds";
import { ActButtons, rowId } from "./row";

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
  const missing = item.missing.map((m) => t(`inbox.missingParts.${m}`)).join(", ");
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
      {x?.guessed && <p className="text-sm text-muted-foreground">{t("inbox.guessed")}</p>}
      {x?.summary && <p className="text-sm">{x.summary}</p>}
      <Facts>
        {x && (
          <Fact label={t("inbox.confidence")}>
            <span className="tabular-nums">{t("inbox.sure", { value: item.score })}</span>
            {missing && (
              <span className="block text-muted-foreground">
                {t("inbox.missing")}: {missing}
              </span>
            )}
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

function EventPreview({ event }: { event: CalendarEvent }) {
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
