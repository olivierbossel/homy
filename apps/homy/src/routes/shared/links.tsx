import { isManager, useCurrentHousehold, useShareWays } from "@homy/core";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { isOver, LinkRow } from "@/components/share/fields";
import { KINDS } from "@/components/share/kinds";
import { useRun } from "@/components/share/lists";
import { type SharedLink, useSharedLinks } from "@/components/share/sources";
import { openShare } from "@/components/share/store";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Empty, Filters, KindFilter, Loading, type SharedFilters } from "./parts";

/** What was said of a link and its name, to search in. */
const wordsOf = (l: SharedLink) =>
  [l.link.name, l.link.created_by_name, ...l.about].filter(Boolean).join(" ").toLowerCase();

/** The member's links of every kind; a manager may see everyone's, and decides on children's. */
export function SharedLinks({ filters, search }: { filters: SharedFilters; search: string }) {
  const { t } = useTranslation();
  const manager = isManager(useCurrentHousehold()?.role);
  const [everyone, setEveryone] = useState(false);
  const all = useSharedLinks(manager && everyone);
  const canMail = useShareWays(!!all?.length).data?.email === true;
  const run = useRun();
  const { kind, old = false, set } = filters;

  const shown = (all ?? []).filter((l) => isOver(l.link) === old);
  const counts = new Map<string, number>();
  for (const l of shown) counts.set(l.type, (counts.get(l.type) ?? 0) + 1);
  const words = search.toLowerCase();
  const list = shown.filter((l) => (!kind || l.type === kind) && wordsOf(l).includes(words));

  return (
    <>
      <Filters>
        <KindFilter
          value={kind}
          counts={[...counts].map(([k, count]) => ({ kind: k, count }))}
          onChange={(k) => set({ kind: k })}
        />
        <Label variant="choice" className="flex min-h-(--control) items-center gap-3 px-2">
          <Switch checked={old} onCheckedChange={(on) => set({ old: on || undefined })} />
          {t("shared.old")}
        </Label>
        {manager && (
          <Label variant="choice" className="flex min-h-(--control) items-center gap-3 px-2">
            <Switch checked={everyone} onCheckedChange={setEveryone} />
            {t("shares.everyone")}
          </Label>
        )}
      </Filters>
      {!all ? (
        <Loading />
      ) : list.length === 0 ? (
        <Empty>
          {t(words || kind ? "shared.nothing" : old ? "shared.noOld" : "shared.noLinks")}
        </Empty>
      ) : (
        <ul className="grid gap-2" data-testid="shared-links" data-arrow-nav="rows">
          {list.map((l) => (
            <LinkRow
              key={`${l.kind}:${l.link.id}`}
              link={l.link}
              icon={KINDS[l.type].icon}
              address={l.address}
              about={l.about}
              place={l.place}
              onEmail={
                canMail
                  ? () => openShare({ name: l.link.name, send: { kind: l.kind, link: l.link } })
                  : undefined
              }
              onEdit={() => openShare({ name: l.link.name, edit: l.edit })}
              onStop={() => run(l.stop(), t("shares.revoked"))}
              onForget={() => run(l.forget(), t("shares.forgotten"))}
              onDecide={
                manager && !l.link.mine
                  ? (yes) =>
                      run(l.decide(l.link.id, yes), t(yes ? "shares.approved" : "shares.refused"))
                  : undefined
              }
            />
          ))}
        </ul>
      )}
    </>
  );
}
