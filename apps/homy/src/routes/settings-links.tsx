import {
  inFilesArea,
  isManager,
  parentFilesPath,
  useAppEnabled,
  useCurrentHousehold,
  useFilesShareOps,
  useFilesShares,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { Check, Copy, FolderOpen, Images, Lock, Trash2, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { CalendarLinksSettings } from "@/apps/calendar/links";
import { ContactLinksSettings } from "@/apps/contacts/links";
import { ShareStatus, useCopyLink } from "@/components/share-link";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

/** The member's share links (a manager may show everyone's): copy, open, stop, approve. */
export function LinksSettings() {
  const { t, i18n } = useTranslation();
  const manager = isManager(useCurrentHousehold()?.role);
  const [everyone, setEveryone] = useState(false);
  const links = useFilesShares({ all: manager && everyone });
  const ops = useFilesShareOps();
  const copy = useCopyLink();
  const navigate = useNavigate();
  const photosOn = useAppEnabled("photos");
  const date = (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium" }).format(new Date(iso));
  const run = (p: Promise<unknown>, done: string) =>
    void p.then(() => toast.success(done)).catch((e) => toast.error(errorMessage(e, t)));
  const list = links.data ?? [];

  return (
    <Section title={t("settings.links")} hint={t("shares.settingsHint")}>
      {manager && (
        <div className="mb-4 flex items-center gap-3">
          <Switch id="links-everyone" checked={everyone} onCheckedChange={setEveryone} />
          <Label variant="choice" htmlFor="links-everyone">
            {t("shares.everyone")}
          </Label>
        </div>
      )}
      {links.isSuccess && list.length === 0 && (
        <p className="text-sm text-muted-foreground">{t("shares.none")}</p>
      )}
      <ul className="grid gap-2" data-testid="settings-links">
        {list.map((l) => (
          <li
            key={l.id}
            className="flex flex-wrap items-center gap-2 rounded-xl bg-secondary/60 px-4 py-3 text-sm"
          >
            <span className="grid min-w-0 flex-1 gap-0.5">
              <span className="flex items-center gap-2">
                <span className="truncate font-medium">{l.label ?? l.name}</span>
                <ShareStatus link={l} />
                {l.has_password && (
                  <Lock
                    className="size-3.5 text-muted-foreground"
                    aria-label={t("shares.withPassword")}
                  />
                )}
              </span>
              <span className="truncate text-xs text-muted-foreground">
                {l.album_id
                  ? [t("shares.album"), l.label && l.name].filter(Boolean).join(" · ")
                  : (l.path ?? (l.label ? l.name : "—"))}
                {!l.mine && ` · ${t("shares.by", { name: l.created_by_name })}`}
                {" · "}
                {l.expires_at
                  ? t("shares.until", { date: date(l.expires_at) })
                  : t("shares.noExpiry")}
                {" · "}
                {t("shares.views", { count: l.views })}
              </span>
            </span>
            {l.status === "pending" && manager && !l.mine && (
              <>
                <Button size="sm" onClick={() => run(ops.decide(l.id, true), t("shares.approved"))}>
                  <Check />
                  {t("shares.approve")}
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => run(ops.decide(l.id, false), t("shares.refused"))}
                >
                  <X />
                  {t("shares.refuse")}
                </Button>
              </>
            )}
            {l.status === "active" && (
              <Button size="sm" variant="outline" onClick={() => void copy(l)}>
                <Copy />
                {t("shares.copy")}
              </Button>
            )}
            {l.album_id && l.status !== "gone" && (l.mine || l.path) && photosOn && (
              <Button
                size="sm"
                variant="ghost"
                onClick={() =>
                  void navigate({ to: "/photos", search: { album: l.album_id ?? undefined } })
                }
              >
                <Images />
                {t("shares.showInPhotos")}
              </Button>
            )}
            {!l.album_id && l.path && inFilesArea(l.path) && (
              <Button
                size="sm"
                variant="ghost"
                onClick={() =>
                  void navigate({
                    to: "/files",
                    search: { path: l.folder ? (l.path ?? "") : parentFilesPath(l.path ?? "") },
                  })
                }
              >
                <FolderOpen />
                {t("shares.show")}
              </Button>
            )}
            {l.status !== "revoked" && (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => run(ops.revoke(l.id), t("shares.revoked"))}
              >
                <Trash2 />
                {t("shares.revoke")}
              </Button>
            )}
          </li>
        ))}
      </ul>
      <CalendarLinksSettings everyone={manager && everyone} />
      <ContactLinksSettings everyone={manager && everyone} />
    </Section>
  );
}
