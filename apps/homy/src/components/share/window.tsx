import { useIsGuest, useShareWays } from "@homy/core";
import { Link, useLocation } from "@tanstack/react-router";
import { IdCard, Link2, type LucideIcon, Mail, UsersRound } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ShareCalendarsEmail,
  ShareCalendarsPanel,
  ShareCalendarsPeople,
} from "@/apps/calendar/links";
import { ShareBooksEmail, ShareBooksPanel, ShareBooksPeople } from "@/apps/contacts/links";
import { ShareTodoEmail, ShareTodoPanel } from "@/apps/todo/links";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ContactPanel } from "./contact";
import { EmailPanel } from "./email";
import { LinkEmail, LinkPanel } from "./link";
import { PeoplePanel } from "./people";
import type { Shareable } from "./store";

type Way = "people" | "link" | "email" | "card";

/**
 * Share anything: one tab for each way the item can be shared, and none when there is only one.
 * Links are for members, not guests; emails need a server that can send them.
 */
export function ShareWindow({ item, onClose }: { item: Shareable; onClose: () => void }) {
  const { t } = useTranslation();
  const guest = useIsGuest();
  const linked = !guest && !!(item.link || item.todo || item.lists);
  const canMail = useShareWays(linked || !!item.send).data?.email === true;
  const [picked, setPicked] = useState<Way | null>(null);
  // The link to send, chosen from its row.
  const [sending, setSending] = useState<string>();
  const onEmail = canMail
    ? (id: string) => {
        setSending(id);
        setPicked("email");
      }
    : undefined;
  const lists = item.lists;

  const ways: { id: Way; label: string; icon: LucideIcon; panel: ReactNode }[] = [];
  if (item.people || lists)
    ways.push({
      id: "people",
      label: t("shares.wayPeople"),
      icon: UsersRound,
      panel: item.people ? (
        <PeoplePanel name={item.name} item={item.people} onClose={onClose} />
      ) : lists?.app === "contacts" ? (
        <ShareBooksPeople first={lists.ids[0]} onClose={onClose} />
      ) : (
        <ShareCalendarsPeople first={lists?.ids[0]} onClose={onClose} />
      ),
    });
  if (linked)
    ways.push({
      id: "link",
      label: t("shares.wayLink"),
      icon: Link2,
      panel: item.link ? (
        <LinkPanel item={item.link} onEmail={onEmail} />
      ) : item.todo ? (
        <ShareTodoPanel item={item.todo} onEmail={onEmail} />
      ) : lists?.app === "contacts" ? (
        <ShareBooksPanel initial={lists.ids} onEmail={onEmail} />
      ) : (
        <ShareCalendarsPanel initial={lists?.ids ?? []} onEmail={onEmail} />
      ),
    });
  if (item.send)
    ways.push({
      id: "email",
      label: t("shares.wayEmail"),
      icon: Mail,
      panel: <EmailPanel kind={item.send.kind} links={[item.send.link]} onSent={onClose} />,
    });
  else if (linked && canMail)
    ways.push({
      id: "email",
      label: t("shares.wayEmail"),
      icon: Mail,
      panel: item.link ? (
        <LinkEmail item={item.link} first={sending} onSent={onClose} />
      ) : item.todo ? (
        <ShareTodoEmail item={item.todo} first={sending} onSent={onClose} />
      ) : lists?.app === "contacts" ? (
        <ShareBooksEmail ids={lists.ids} first={sending} onSent={onClose} />
      ) : (
        <ShareCalendarsEmail ids={lists?.ids ?? []} first={sending} onSent={onClose} />
      ),
    });
  if (item.contact)
    ways.push({
      id: "card",
      label: t("shares.wayCard"),
      icon: IdCard,
      panel: <ContactPanel contact={item.contact} />,
    });
  if (item.edit) ways.push({ id: "link", label: "", icon: Link2, panel: item.edit(onClose) });
  const elsewhere = useLocation({ select: (l) => l.pathname !== "/shared" });
  const way = ways.some((w) => w.id === picked) ? picked : ways[0]?.id;

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg" data-testid="share-window">
        <Tabs
          value={way ?? ""}
          onValueChange={(v) => setPicked(v as Way)}
          className="contents"
          activationMode="manual"
        >
          <DialogHeader>
            <DialogTitle className="truncate pr-8 leading-tight">
              {item.edit
                ? t("shares.changeTitle")
                : (item.title ?? t("shares.title", { name: item.name }))}
            </DialogTitle>
            <DialogDescription className="sr-only">{t("shares.windowHint")}</DialogDescription>
            {ways.length > 1 && (
              <TabsList aria-label={t("shares.ways")} className="mt-2 max-w-full">
                {ways.map(({ id, label, icon: Icon }) => (
                  <TabsTrigger key={id} value={id}>
                    <Icon className="max-sm:hidden" />
                    {label}
                  </TabsTrigger>
                ))}
              </TabsList>
            )}
          </DialogHeader>
          <DialogBody>
            {ways.length > 1
              ? ways.map((w) => (
                  <TabsContent
                    key={w.id}
                    value={w.id}
                    className="grid grid-cols-[minmax(0,1fr)] gap-5 motion-safe:animate-in motion-safe:fade-in-0"
                  >
                    {w.panel}
                  </TabsContent>
                ))
              : ways[0]?.panel}
            {elsewhere && !item.send && !item.edit && (
              <Button asChild variant="link" className="justify-self-start px-0">
                <Link to="/shared" onClick={onClose}>
                  {t("shared.seeAll")}
                </Link>
              </Button>
            )}
          </DialogBody>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
