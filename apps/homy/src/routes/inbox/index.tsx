import { formatDate, type InboxEntry, type InboxItem, inboxTitle, useInboxFeed } from "@homy/core";
import { Link } from "@tanstack/react-router";
import {
  Camera,
  ChevronRight,
  Expand,
  Inbox as InboxIcon,
  SlidersHorizontal,
  Upload,
} from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { PageHeader } from "@/components/page-bar";
import { AddingTo, useSpaceCard } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { useMedia } from "@/lib/media";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { useSendFiles } from "@/lib/send-files";
import { EditDialog } from "./edit-dialog";
import { type Act, GROUPS, groupOf, type InboxGroup, useDescribe } from "./kinds";
import { InboxPanel } from "./panel";
import { InboxRow, rowId } from "./row";
import { InboxSettingsDialog } from "./settings-dialog";

export function InboxPage() {
  const { t } = useTranslation();
  const feed = useInboxFeed();
  const describe = useDescribe();
  const card = useSpaceCard();
  const desktop = useMedia("(min-width: 1024px)");
  const fileRef = useRef<HTMLInputElement>(null);
  const cameraRef = useRef<HTMLInputElement>(null);
  const { sendFiles, pending } = useSendFiles();
  const [openId, setOpenId] = useState<string | null>(null);
  const [editId, setEditId] = useState<string | null>(null);
  const [asked, setAsked] = useState<{ entry: InboxEntry; act: Act } | null>(null);
  const [settings, setSettings] = useState(false);
  const [only, setOnly] = useState<InboxGroup | "all">("all");
  // Answered entries fold away while the list is asked for again.
  const [gone, setGone] = useState<ReadonlySet<string>>(new Set());

  const entries = feed.data?.entries ?? [];
  const kinds = GROUPS.filter((k) => entries.some((e) => groupOf(e) === k));
  const filter = only !== "all" && kinds.includes(only) ? only : "all";
  const listed = entries.filter((e) => filter === "all" || groupOf(e) === filter);
  const left = entries.filter((e) => !gone.has(e.id));
  const open = left.find((e) => e.id === openId);
  const editing = left.find((e) => e.id === editId)?.thing;
  const documents = entries.filter((e) => e.thing.kind === "document").length;
  const older = Math.max(0, (feed.data?.documents_total ?? 0) - documents);

  // An entry that has really left is forgotten: another one may come back in its place, such as new
  // photos from the same visitor.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the list was asked for again
  useEffect(() => {
    setGone((g) => {
      const still = [...g].filter((id) => entries.some((e) => e.id === id));
      return still.length === g.size ? g : new Set(still);
    });
  }, [feed.data]);
  // Today opens one of them here.
  const linked = useOpenParam("/inbox")?.id;
  useEffect(() => {
    if (linked) setOpenId(linked);
  }, [linked]);

  // The keyboard goes on from the next entry once the one it was on has left.
  const next = useRef<string | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: looks again each time the list changes
  useEffect(() => {
    if (!next.current || document.activeElement !== document.body) return;
    document.getElementById(rowId(next.current))?.focus({ preventScroll: true });
    next.current = null;
  }, [feed.data, gone]);

  const answered = (entry: InboxEntry) => {
    const rest = listed.filter((e) => !gone.has(e.id));
    const i = rest.findIndex((e) => e.id === entry.id);
    next.current = (rest[i + 1] ?? rest[i - 1])?.id ?? null;
    setGone((g) => new Set(g).add(entry.id));
    setAsked(null);
    setEditId(null);
    setOpenId((o) => (o === entry.id ? null : o));
  };
  const act = (entry: InboxEntry, a: Act) => {
    if (a.opens === "edit") setEditId(entry.id);
    else if (a.refuses) setAsked({ entry, act: a });
    else a.run(() => answered(entry));
  };

  // What an entry's context menu (right click, long press) offers.
  const menu = (entry: InboxEntry, acts: Act[]): ItemActions => [
    { label: t("inbox.preview"), icon: Expand, onSelect: () => setOpenId(entry.id) },
    ...acts.map((a) => ({
      label: a.label,
      icon: a.icon,
      disabled: a.disabled,
      destructive: !!a.refuses || !!a.removes,
      separated: !!a.refuses,
      onSelect: () => act(entry, a),
    })),
    entry.thing.kind === "document" && card.action(entry.thing.item.space_id),
  ];

  const pick = (input: HTMLInputElement) => {
    void sendFiles(input.files);
    input.value = "";
  };

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("nav.inbox")}
        subtitle={
          <>
            {feed.data && (
              <p className="mt-1 text-sm text-muted-foreground tabular-nums">
                {t("inbox.waiting", { count: left.length + older })}
              </p>
            )}
            {/* What is sent here waits in the member's own space until it is accepted. */}
            <AddingTo space="mine" className="mt-1.5" />
          </>
        }
        place={feed.data ? t("inbox.waiting", { count: left.length + older }) : undefined}
        main={{
          label: t("inbox.upload"),
          icon: Upload,
          pending,
          onSelect: () => fileRef.current?.click(),
        }}
        extra={
          !desktop && {
            label: t("inbox.scan"),
            icon: Camera,
            onSelect: () => cameraRef.current?.click(),
          }
        }
        actions={[
          {
            label: t("inbox.settings"),
            icon: SlidersHorizontal,
            onSelect: () => setSettings(true),
          },
        ]}
      >
        <input
          ref={cameraRef}
          type="file"
          accept="image/*"
          capture="environment"
          className="sr-only"
          tabIndex={-1}
          onChange={(e) => pick(e.target)}
        />
        <input
          ref={fileRef}
          type="file"
          multiple
          accept="image/*,application/pdf,text/plain"
          className="sr-only"
          tabIndex={-1}
          onChange={(e) => pick(e.target)}
        />
      </PageHeader>

      {kinds.length > 1 && (
        <Select value={filter} onValueChange={(v) => setOnly(v as InboxGroup | "all")}>
          <SelectTrigger aria-label={t("inbox.filter")} className="w-fit">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">{t("inbox.all")}</SelectItem>
            {kinds.map((k) => (
              <SelectItem key={k} value={k}>
                {t(`inbox.kindsMany.${k}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )}

      {feed.isLoading ? (
        <div className="panel grid gap-3 p-(--panel-pad)">
          {[0, 1, 2].map((i) => (
            <Skeleton key={i} className="h-16 rounded-2xl" />
          ))}
        </div>
      ) : left.length === 0 ? (
        <section className="panel flex flex-col items-center gap-4 px-6 py-16 text-center">
          <span className="tile size-14" style={tileStyle("inbox")}>
            <InboxIcon className="size-6" strokeWidth={1.5} />
          </span>
          <div>
            <p className="text-lg font-medium">{t("inbox.emptyTitle")}</p>
            <p className="mx-auto mt-1 max-w-md text-muted-foreground">{t("inbox.emptyBody")}</p>
          </div>
        </section>
      ) : (
        <div className="flex items-start">
          <div className="@container/inbox min-w-0 flex-1">
            <ul
              aria-label={t("inbox.list")}
              className="panel focus-inset divide-y divide-border/60 overflow-hidden"
              data-arrow-nav="rows"
            >
              {listed.map((entry) => {
                const shown = describe(entry);
                return (
                  <ItemMenu key={entry.id} actions={menu(entry, shown.acts)}>
                    <InboxRow
                      entry={entry}
                      shown={shown}
                      active={entry.id === open?.id}
                      leaving={gone.has(entry.id)}
                      onOpen={() => setOpenId((o) => (o === entry.id ? null : entry.id))}
                      onAct={(a) => act(entry, a)}
                    />
                  </ItemMenu>
                );
              })}
            </ul>
            {older > 0 && (
              <p className="px-4 pt-3 text-sm text-muted-foreground">
                {t("inbox.more", { count: older })}
              </p>
            )}
          </div>
          <InboxPanel
            open={open ? { entry: open, shown: describe(open) } : null}
            onAct={act}
            onClose={() => setOpenId(null)}
          />
        </div>
      )}

      <Accepted items={feed.data?.accepted ?? []} />

      {card.dialog}
      <EditDialog
        item={editing?.kind === "document" ? editing.item : null}
        onClose={() => setEditId(null)}
        onReject={() => {
          const entry = left.find((e) => e.id === editId);
          const reject = entry && describe(entry).acts.find((a) => a.refuses);
          if (entry && reject) setAsked({ entry, act: reject });
        }}
        onAccepted={() => {
          const entry = left.find((e) => e.id === editId);
          if (entry) answered(entry);
        }}
      />
      <Dialog open={!!asked} onOpenChange={(o) => !o && setAsked(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle className="pr-6 leading-snug break-words">
              {asked?.act.refuses?.title}
            </DialogTitle>
            <DialogDescription>{asked?.act.refuses?.body}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setAsked(null)}>
              {t("docs.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={asked?.act.disabled}
              onClick={() => asked?.act.run(() => answered(asked.entry))}
            >
              {asked?.act.label}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
      <InboxSettingsDialog open={settings} onOpenChange={setSettings} />
    </div>
  );
}

const OPEN_AT = { document: "/documents", invoice: "/money/bills", photo: "/photos" };

/** What Homy accepted by itself in the last days, folded: nothing arrives unseen. */
function Accepted({ items }: { items: InboxItem[] }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const [open, setOpen] = useState(false);
  if (!items.length) return null;
  return (
    <section className="panel overflow-hidden">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
        className="focus-inset flex min-h-(--control) w-full items-center gap-3 px-4 py-3 text-left text-sm font-medium"
      >
        <ChevronRight
          aria-hidden
          className={`size-4 text-muted-foreground transition-transform motion-reduce:transition-none ${open ? "rotate-90" : ""}`}
        />
        {t("inbox.acceptedByHomy", { count: items.length })}
      </button>
      <div
        id={id}
        inert={!open}
        className={`grid transition-[grid-template-rows] duration-200 motion-reduce:transition-none ${open ? "grid-rows-[1fr]" : "grid-rows-[0fr]"}`}
      >
        <div className="min-h-0 overflow-hidden">
          <p className="px-4 pb-2 text-sm text-muted-foreground">{t("inbox.acceptedByHomyHint")}</p>
          <ul className="focus-inset divide-y divide-border/60" data-arrow-nav="rows">
            {items.map((item) => (
              <li key={item.id}>
                <Link
                  to={OPEN_AT[(item.filed_as ?? "document") as keyof typeof OPEN_AT]}
                  search={{ open: item.filed_id ?? undefined }}
                  className="flex min-h-(--control) items-center gap-3 px-4 py-3 hover:bg-accent/50"
                >
                  <span className="min-w-0 flex-1 truncate">{inboxTitle(item)}</span>
                  <span className="shrink-0 text-sm text-muted-foreground tabular-nums">
                    {t("inbox.score", { value: item.score })} ·{" "}
                    {formatDate(item.updated_at, i18n.language)}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </div>
      </div>
    </section>
  );
}
