import {
  type FilesShareLink,
  inFilesArea,
  isManager,
  parentFilesPath,
  shareUrl,
  useAppEnabled,
  useCurrentHousehold,
  useFilesShareOps,
  useFilesShares,
  useShareWays,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { FileText, FolderOpen, Images, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { CalendarLinksSettings } from "@/apps/calendar/links";
import { ContactLinksSettings } from "@/apps/contacts/links";
import { LinkRow, useLinkOrigin } from "@/components/share/fields";
import { Decide, useRun } from "@/components/share/lists";
import { openShare } from "@/components/share/store";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Section } from "./settings-ui";

/** The member's share links (a manager may show everyone's): copy, open, stop, approve. */
export function LinksSettings() {
  const { t } = useTranslation();
  const manager = isManager(useCurrentHousehold()?.role);
  const [everyone, setEveryone] = useState(false);
  const links = useFilesShares({ all: manager && everyone });
  const ops = useFilesShareOps();
  const origin = useLinkOrigin();
  const run = useRun();
  const navigate = useNavigate();
  const photosOn = useAppEnabled("photos");
  const documentsOn = useAppEnabled("documents");
  const list = links.data ?? [];
  const canMail = useShareWays(list.length > 0).data?.email === true;

  /** Where the item of a link is, when the member can go there. */
  const placeOf = (l: FilesShareLink) => {
    if (l.status === "gone" || !(l.mine || l.path)) return null;
    if (l.album_id) {
      const albumId = l.album_id;
      return (
        photosOn && {
          label: t("shares.showInPhotos"),
          icon: Images,
          go: () => void navigate({ to: `/photos/${albumId}` }),
        }
      );
    }
    if (l.document_id || l.folder_id) {
      const search = l.document_id ? { open: l.document_id } : { folder: l.folder_id };
      return (
        documentsOn && {
          label: t("shares.showInDocuments"),
          icon: FileText,
          go: () => void navigate({ to: "/documents", search }),
        }
      );
    }
    const path = l.path;
    if (!path || !inFilesArea(path)) return null;
    return {
      label: t("shares.show"),
      icon: FolderOpen,
      go: () =>
        void navigate({
          to: "/files",
          search: { path: l.folder ? path : parentFilesPath(path) },
        }),
    };
  };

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
        {list.map((l) => {
          const place = placeOf(l);
          return (
            <LinkRow
              key={l.id}
              link={l}
              address={shareUrl(l, origin)}
              about={[
                l.path && inFilesArea(l.path)
                  ? l.path
                  : [l.album_id && t("shares.album"), l.name !== l.item_name && l.item_name]
                      .filter(Boolean)
                      .join(" · "),
                l.allow_uploads && t("shares.takesPhotos"),
                l.strip_location && t("shares.withoutLocation"),
              ]}
              onEmail={
                canMail
                  ? () => openShare({ name: l.name, send: { kind: "files", link: l } })
                  : undefined
              }
              end={
                <>
                  {place && (
                    <Button size="sm" variant="ghost" onClick={place.go}>
                      <place.icon />
                      {place.label}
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
                </>
              }
            >
              <Decide link={l} decide={ops.decide} />
            </LinkRow>
          );
        })}
      </ul>
      <CalendarLinksSettings everyone={manager && everyone} />
      <ContactLinksSettings everyone={manager && everyone} />
    </Section>
  );
}
