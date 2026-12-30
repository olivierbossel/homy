import { isManager, runEach, useCurrentHousehold, useShareWays } from "@homy/core";
import { Ban, Check, Copy, ListChecks, Trash2, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import type { ItemActions } from "@/components/item-menu";
import { LinkRow } from "@/components/share/fields";
import { KINDS } from "@/components/share/kinds";
import { isOver, linkCan } from "@/components/share/link-can";
import { useRun } from "@/components/share/lists";
import { type SharedLink, useSharedLinks } from "@/components/share/sources";
import { openShare } from "@/components/share/store";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Empty, Filters, KindFilter, Loading, type SharedFilters } from "./parts";
import {
  ConfirmMany,
  PickedBar,
  SelectButton,
  type Selecting,
  usePicked,
  useReport,
} from "./selecting";

const keyOf = (l: SharedLink) => `${l.kind}:${l.link.id}`;

/** What was said of a link and its name, to search in. */
const wordsOf = (l: SharedLink) =>
  [l.link.name, l.link.created_by_name, ...l.about].filter(Boolean).join(" ").toLowerCase();

/** The member's links of every kind; a manager may see everyone's, and decides on children's. */
export function SharedLinks({
  filters,
  search,
  selecting,
}: {
  filters: SharedFilters;
  search: string;
  selecting: Selecting;
}) {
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

  const order = list.map(keyOf);
  const picked = usePicked(selecting, order, JSON.stringify([kind, old, everyone, words]));
  const report = useReport();
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState<{ what: "stop" | "forget"; rows: SharedLink[] } | null>(
    null,
  );
  /** Only those of the picked ones that allow it. */
  const allow = (test: (l: SharedLink) => boolean) =>
    list.filter((l) => picked.keys.has(keyOf(l)) && test(l));
  const active = allow((l) => linkCan(l.link).copy);
  const waiting = allow((l) => manager && !l.link.mine && linkCan(l.link).decide);
  const stoppable = allow((l) => linkCan(l.link).stop);
  const over = allow((l) => linkCan(l.link).forget);

  const each = async (
    rows: SharedLink[],
    act: (l: SharedLink) => Promise<unknown>,
    said: (count: number) => string,
  ) => {
    setBusy(true);
    const result = await runEach(rows, act);
    setBusy(false);
    report(result, said(result.done.length));
    picked.settle(result.failed.map((f) => keyOf(f.row)));
  };
  const decide = (yes: boolean) =>
    void each(
      waiting,
      (l) => l.decide(l.link.id, yes),
      (count) => t(yes ? "shared.manyApproved" : "shared.manyRefused", { count }),
    );
  const copyAll = async () => {
    try {
      await navigator.clipboard.writeText(active.map((l) => l.address).join("\n"));
      toast.success(t("shared.manyCopied", { count: active.length }));
    } catch {
      toast.error(t("shares.copyFailed"));
    }
  };
  const actions: ItemActions = [
    waiting.length > 0 && {
      label: t("shares.approve"),
      icon: Check,
      onSelect: () => decide(true),
    },
    active.length > 0 && {
      label: t("shared.copyMany"),
      icon: Copy,
      onSelect: () => void copyAll(),
    },
    waiting.length > 0 && {
      label: t("shares.refuse"),
      icon: X,
      destructive: true,
      onSelect: () => decide(false),
    },
    stoppable.length > 0 && {
      label: t("shares.revoke"),
      icon: Ban,
      destructive: true,
      onSelect: () => setConfirm({ what: "stop", rows: stoppable }),
    },
    over.length > 0 && {
      label: t("shares.forget"),
      icon: Trash2,
      destructive: true,
      onSelect: () => setConfirm({ what: "forget", rows: over }),
    },
  ];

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
        <SelectButton selecting={selecting} disabled={!list.length} />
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
              key={keyOf(l)}
              picking={picked.of(keyOf(l))}
              pickedActions={actions}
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
      <PickedBar
        selecting={selecting}
        count={picked.keys.size}
        busy={busy}
        actions={[
          {
            label: t("shared.selectAll"),
            icon: ListChecks,
            onSelect: () => picked.pickAll(order),
          },
          ...actions,
        ]}
      />
      {confirm && (
        <ConfirmMany
          title={t(confirm.what === "stop" ? "shared.stopTitle" : "shared.forgetTitle", {
            count: confirm.rows.length,
          })}
          body={t(confirm.what === "stop" ? "shared.stopBody" : "shared.forgetBody")}
          action={t(confirm.what === "stop" ? "shares.revoke" : "shares.forget")}
          onClose={() => setConfirm(null)}
          onConfirm={() =>
            void each(
              confirm.rows,
              (l) => l[confirm.what](),
              (count) =>
                t(confirm.what === "stop" ? "shared.manyStopped" : "shared.manyForgotten", {
                  count,
                }),
            )
          }
        />
      )}
    </>
  );
}
