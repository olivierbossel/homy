import {
  type DocumentKind,
  type DocumentPreferences,
  type DocumentSettings,
  documentKinds,
  scanModes,
  standardFolders,
  useCurrentHousehold,
  useDocumentPreferences,
  useDocumentSettings,
  useOrganizeDocuments,
  useSetDocumentPreferences,
  useSetDocumentSettings,
} from "@homy/core";
import { FolderTree, Loader2, Settings2 } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Choice, Group, NumberField, Toggle } from "@/components/settings-fields";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";

type Tab = "me" | "household";

/** The household's choice of scan colour, in the member's list. */
const HOUSEHOLD = "household";
/** What a member types to keep a kind out of folders (an empty rule on the server). */
const NO_FOLDER = "-";

/** The gear in the Documents header and the sheet it opens, on my preferences. A link with
 * `?open=settings` opens it on the household's settings. */
export function DocumentSettingsButton({ initiallyOpen = false }: { initiallyOpen?: boolean }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(initiallyOpen);
  const [tab, setTab] = useState<Tab>(initiallyOpen ? "household" : "me");
  useEffect(() => {
    if (initiallyOpen) {
      setTab("household");
      setOpen(true);
    }
  }, [initiallyOpen]);
  return (
    <>
      <Button
        variant="outline"
        className="size-11 shrink-0 rounded-full"
        aria-label={t("docs.settings")}
        onClick={() => {
          setTab("me");
          setOpen(true);
        }}
      >
        <Settings2 />
      </Button>
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent className="gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-md">
          <SheetHeader className="border-b border-border p-6">
            <SheetTitle>{t("docs.settings")}</SheetTitle>
            <SheetDescription>
              {tab === "me" ? t("docSettings.meHint") : t("docSettings.householdHint")}
            </SheetDescription>
          </SheetHeader>
          <Tabs value={tab} onValueChange={(v) => setTab(v as Tab)} className="gap-6 p-6">
            <TabsList className="w-full">
              <TabsTrigger value="me">{t("docSettings.tabMe")}</TabsTrigger>
              <TabsTrigger value="household">{t("docSettings.tabHousehold")}</TabsTrigger>
            </TabsList>
            <TabsContent value="me">
              <DocumentPreferencesPanel />
            </TabsContent>
            <TabsContent value="household">
              <DocumentSettingsPanel />
            </TabsContent>
          </Tabs>
        </SheetContent>
      </Sheet>
    </>
  );
}

/** The household's Documents settings: the owner and admins change them, others read them. */
export function DocumentSettingsPanel() {
  const { t } = useTranslation();
  const role = useCurrentHousehold()?.role;
  const canEdit = role === "owner" || role === "admin";
  const apps: readonly string[] = useCurrentHousehold()?.apps ?? [];
  const saved = useDocumentSettings().data;
  const save = useSetDocumentSettings();
  const organize = useOrganizeDocuments();
  const [s, setS] = useState<DocumentSettings | null>(null);
  useEffect(() => {
    if (saved) setS(saved);
  }, [saved]);
  if (!s) return null;
  const update = (next: DocumentSettings) => {
    setS(next);
    save.mutate(next, {
      onSuccess: () => toast.success(t("docSettings.saved"), { id: "document-settings" }),
      onError: (e) => {
        toast.error(errorMessage(e, t));
        if (saved) setS(saved);
      },
    });
  };
  const filing = (f: Partial<DocumentSettings["filing"]>) =>
    update({ ...s, filing: { ...s.filing, ...f } });
  const tags = (x: Partial<DocumentSettings["tags"]>) =>
    update({ ...s, tags: { ...s.tags, ...x } });
  const off = s.filing.preset === "off";
  return (
    <div className="grid gap-8">
      {!canEdit && (
        <p className="rounded-2xl bg-secondary px-4 py-3 text-sm">{t("docSettings.readOnly")}</p>
      )}
      <Group title={t("docSettings.filing")}>
        <Choice
          label={t("docSettings.preset")}
          hint={t("docSettings.presetHint")}
          value={s.filing.preset}
          disabled={!canEdit}
          onChange={(v) => filing({ preset: v as DocumentSettings["filing"]["preset"] })}
          options={(["standard", "minimal", "off"] as const).map((p) => [
            p,
            t(`docSettings.presets.${p}`),
          ])}
        />
        <Choice
          label={t("docSettings.language")}
          hint={t("docSettings.languageHint")}
          value={s.filing.language}
          disabled={!canEdit || off}
          onChange={(v) => filing({ language: v as DocumentSettings["filing"]["language"] })}
          options={(["en", "fr"] as const).map((l) => [l, t(`docSettings.languages.${l}`)])}
        />
        <Toggle
          label={t("docSettings.createFolders")}
          hint={t("docSettings.createFoldersHint")}
          checked={s.filing.create_folders}
          disabled={!canEdit || off}
          onChange={(v) => filing({ create_folders: v })}
        />
        {!off && (
          <Rules
            rules={s.filing.rules}
            standard={s.filing.preset === "standard"}
            language={s.filing.language}
            disabled={!canEdit}
            onChange={(rules) => filing({ rules })}
          />
        )}
        <div className="grid gap-2">
          <Button
            variant="outline"
            className="justify-self-start rounded-full"
            disabled={off || organize.isPending}
            onClick={() =>
              organize.mutate(undefined, {
                onSuccess: (r) => toast.success(t("docs.organized", { count: r.moved })),
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {organize.isPending ? <Loader2 className="animate-spin" /> : <FolderTree />}
            {t("docs.organize")}
          </Button>
          <p className="text-sm text-muted-foreground">{t("docs.organizeHint")}</p>
        </div>
      </Group>

      <Group title={t("docSettings.entries")}>
        <Choice
          label={t("docSettings.entriesAuto")}
          hint={t("docSettings.entriesAutoHint")}
          value={s.entries.auto}
          disabled={!canEdit}
          onChange={(v) =>
            update({
              ...s,
              entries: { ...s.entries, auto: v as DocumentSettings["entries"]["auto"] },
            })
          }
          options={(["off", "exact", "confident"] as const).map((a) => [
            a,
            t(`docSettings.entriesAutos.${a}`),
          ])}
        />
        {(
          [
            ["bills", "entriesBills", "invoices"],
            ["expenses", "entriesExpenses", "accounts"],
            ["subscriptions", "entriesSubscriptions", "subscriptions"],
            ["events", "entriesEvents", "calendar"],
          ] as const
        )
          .filter(([, , app]) => apps.includes(app))
          .map(([k, key]) => (
            <Toggle
              key={k}
              label={t(`docSettings.${key}`)}
              hint={t(`docSettings.${key}Hint`)}
              checked={s.entries[k]}
              disabled={!canEdit}
              onChange={(v) => update({ ...s, entries: { ...s.entries, [k]: v } })}
            />
          ))}
      </Group>

      <Group title={t("docSettings.tags")}>
        <Toggle
          label={t("docSettings.tagIssuer")}
          hint={t("docSettings.tagIssuerHint")}
          checked={s.tags.issuer}
          disabled={!canEdit}
          onChange={(v) => tags({ issuer: v })}
        />
        <Toggle
          label={t("docSettings.tagYear")}
          hint={t("docSettings.tagYearHint")}
          checked={s.tags.year}
          disabled={!canEdit}
          onChange={(v) => tags({ year: v })}
        />
        <Toggle
          label={t("docSettings.preferKnown")}
          hint={t("docSettings.preferKnownHint")}
          checked={s.tags.prefer_known}
          disabled={!canEdit}
          onChange={(v) => tags({ prefer_known: v })}
        />
        <NumberField
          label={t("docSettings.maxTags")}
          unit={t("docSettings.maxTagsUnit")}
          value={s.tags.max}
          min={1}
          max={10}
          disabled={!canEdit}
          onChange={(n) => tags({ max: n })}
        />
      </Group>

      <Group title={t("docSettings.other")}>
        <Toggle
          label={t("docSettings.duplicates")}
          hint={t("docSettings.duplicatesHint")}
          checked={s.warn_duplicates}
          disabled={!canEdit}
          onChange={(v) => update({ ...s, warn_duplicates: v })}
        />
        <Choice
          label={t("docSettings.scanMode")}
          hint={t("docSettings.scanModeHint")}
          value={s.scan_mode}
          disabled={!canEdit}
          onChange={(v) => update({ ...s, scan_mode: v as DocumentSettings["scan_mode"] })}
          options={scanModes.map((m) => [m, t(`docs.scan.modes.${m}`)])}
        />
      </Group>
    </div>
  );
}

/** One folder template per kind; empty keeps the preset's, a dash keeps the kind out of folders. */
function Rules({
  rules,
  standard,
  language,
  disabled,
  onChange,
}: {
  rules: Record<string, string>;
  standard: boolean;
  language: "en" | "fr";
  disabled: boolean;
  onChange: (rules: Record<string, string>) => void;
}) {
  const { t } = useTranslation();
  return (
    <details className="group rounded-2xl bg-secondary/60 p-4" open={Object.keys(rules).length > 0}>
      <summary className="cursor-pointer text-sm font-medium">{t("docSettings.rules")}</summary>
      <p className="mt-2 text-sm text-muted-foreground">{t("docSettings.rulesHint")}</p>
      <div className="mt-4 grid gap-3">
        {documentKinds
          .filter((k) => k !== "other")
          .map((k) => (
            <Rule
              key={k}
              kind={k}
              value={rules[k]}
              placeholder={standard ? (standardFolders[language][k] ?? "") : "{year}"}
              disabled={disabled}
              onChange={(v) => {
                const next = { ...rules };
                if (v === undefined) delete next[k];
                else next[k] = v;
                onChange(next);
              }}
            />
          ))}
      </div>
    </details>
  );
}

function Rule({
  kind,
  value,
  placeholder,
  disabled,
  onChange,
}: {
  kind: DocumentKind;
  value: string | undefined;
  placeholder: string;
  disabled: boolean;
  /** `undefined` takes the rule away. */
  onChange: (v: string | undefined) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const shown = value === undefined ? "" : value === "" ? NO_FOLDER : value;
  const [text, setText] = useState(shown);
  useEffect(() => setText(shown), [shown]);
  const commit = () => {
    const v = text.trim();
    if (v === shown) return;
    onChange(v === "" ? undefined : v === NO_FOLDER ? "" : v);
  };
  return (
    <div className="grid grid-cols-[7.5rem_1fr] items-center gap-3">
      <label htmlFor={id} className="truncate text-sm">
        {t(`kinds.${kind}`)}
      </label>
      <Input
        id={id}
        value={text}
        placeholder={placeholder}
        disabled={disabled}
        aria-label={t("docSettings.ruleFor", { kind: t(`kinds.${kind}`) })}
        className="h-9 rounded-xl bg-background"
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()}
      />
    </div>
  );
}

/** My own Documents preferences. */
export function DocumentPreferencesPanel() {
  const { t } = useTranslation();
  const saved = useDocumentPreferences().data;
  const save = useSetDocumentPreferences();
  const [p, setP] = useState<DocumentPreferences | null>(null);
  useEffect(() => {
    if (saved) setP(saved);
  }, [saved]);
  if (!p) return null;
  const set = <K extends keyof DocumentPreferences>(k: K, v: DocumentPreferences[K]) => {
    const next = { ...p, [k]: v };
    setP(next);
    save.mutate(next, {
      onSuccess: () => toast.success(t("docPrefs.saved"), { id: "document-preferences" }),
      onError: (e) => {
        toast.error(errorMessage(e, t));
        if (saved) setP(saved);
      },
    });
  };
  return (
    <div className="grid gap-8">
      <Group title={t("docPrefs.chat")}>
        <Choice
          label={t("docPrefs.chatFiling")}
          hint={t("docPrefs.chatFilingHint")}
          value={p.chat_filing}
          disabled={false}
          onChange={(v) => set("chat_filing", v as DocumentPreferences["chat_filing"])}
          options={(["auto", "review"] as const).map((c) => [c, t(`docPrefs.chatFilings.${c}`)])}
        />
      </Group>
      <Group title={t("docPrefs.scanner")}>
        <Choice
          label={t("docPrefs.scanMode")}
          hint={t("docPrefs.scanModeHint")}
          value={p.scan_mode ?? HOUSEHOLD}
          disabled={false}
          onChange={(v) =>
            set("scan_mode", v === HOUSEHOLD ? null : (v as DocumentPreferences["scan_mode"]))
          }
          options={[
            [HOUSEHOLD, t("docPrefs.household")],
            ...scanModes.map((m) => [m, t(`docs.scan.modes.${m}`)] as [string, string]),
          ]}
        />
        <Toggle
          label={t("docPrefs.autoCrop")}
          hint={t("docPrefs.autoCropHint")}
          checked={p.auto_crop}
          disabled={false}
          onChange={(v) => set("auto_crop", v)}
        />
      </Group>
      <Group title={t("docPrefs.view")}>
        <Choice
          label={t("docPrefs.sort")}
          hint={t("docPrefs.sortHint")}
          value={p.sort}
          disabled={false}
          onChange={(v) => set("sort", v as DocumentPreferences["sort"])}
          options={(["date", "added", "title"] as const).map((o) => [o, t(`docs.sorts.${o}`)])}
        />
        <Toggle
          label={t("docPrefs.showFolders")}
          hint={t("docPrefs.showFoldersHint")}
          checked={p.show_folders}
          disabled={false}
          onChange={(v) => set("show_folders", v)}
        />
      </Group>
    </div>
  );
}
