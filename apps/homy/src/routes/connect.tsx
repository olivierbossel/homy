import {
  candidate,
  connectRemote,
  type FoundServer,
  hostOf,
  type Language,
  languages,
  parseServerLink,
  type ServerLink,
  serverName,
  useFoundServers,
  useHomy,
  useServerSetup,
  useSession,
} from "@homy/core";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { ArrowLeft, ChevronRight, ExternalLink, Loader2, QrCode, Server } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { LANGUAGE_LABELS, saveLanguage } from "@/lib/language";
import { openLink } from "@/platform/open-link";
import { STOP_SCAN } from "@/platform/setup";

const GUIDE = "https://github.com/olivierbossel/homy/blob/main/docs/self-hosting.md";

export interface ConnectSearch {
  /** Where the member is in the steps; nothing is the welcome. In the address, so Back works. */
  step?: "find" | "none";
  /** The `homy://connect` link the app was opened with. */
  link?: string;
}

export function connectSearch(s: Record<string, unknown>): ConnectSearch {
  return {
    step: s.step === "find" || s.step === "none" ? s.step : undefined,
    link: typeof s.link === "string" ? s.link : undefined,
  };
}

/** Sets an installed app up: language, finding the server, checking it, confirming it. */
export function ConnectPage() {
  const hydrated = useSession((s) => s.hydrated);
  const { step, link } = useSearch({ strict: false }) as ConnectSearch;
  const { session, remote } = useHomy();
  const setup = useServerSetup();
  const [opened, setOpened] = useState<ServerLink | null>(null);

  // A link never acts by itself: it only fills this page, until the member says yes.
  const reset = setup.reset;
  useEffect(() => {
    reset();
    setOpened(link ? parseServerLink(link) : null);
  }, [link, reset]);
  // Left without choosing: back to the way the app reached its server.
  useEffect(() => () => void connectRemote(session, remote), [session, remote]);

  if (!hydrated) return null;
  if (setup.checked && !opened) return <Confirm setup={setup} />;
  if (opened) return <FromLink setup={setup} link={opened} onClose={() => setOpened(null)} />;
  if (step === "none") return <NoServer />;
  if (step === "find" || link) return <Find setup={setup} badLink={!!link} />;
  return <Welcome />;
}

type Setup = ReturnType<typeof useServerSetup>;

/** Confirms a server, then opens the page that comes next. */
function useConfirm() {
  const navigate = useNavigate();
  const [pending, setPending] = useState(false);
  const confirm = async (setup: Setup, server: NonNullable<Setup["checked"]>) => {
    setPending(true);
    const to = await setup.confirm(server);
    if (to === "/register") await navigate({ to, search: { invite: server.invite } });
    else await navigate({ to });
  };
  return { confirm, pending };
}

function Welcome() {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();
  const choice = (step: "find" | "none", title: string, hint: string) => (
    <Button
      variant="outline"
      className="h-auto min-h-16 justify-between gap-4 rounded-2xl px-5 py-3 text-left whitespace-normal"
      onClick={() => navigate({ to: "/connect", search: { step } })}
    >
      <span className="grid gap-0.5">
        <span className="text-base font-medium">{title}</span>
        <span className="text-sm font-normal text-muted-foreground">{hint}</span>
      </span>
      <ChevronRight className="size-5 shrink-0 text-muted-foreground" />
    </Button>
  );
  return (
    <AuthLayout title={t("setup.welcomeTitle")} hint={t("setup.welcomeHint")}>
      <div className="grid gap-3">
        <ToggleGroup
          type="single"
          variant="outline"
          className="mb-4"
          aria-label={t("settings.language")}
          value={i18n.language}
          onValueChange={(v) => {
            if (!v) return;
            void i18n.changeLanguage(v);
            saveLanguage(v as Language);
          }}
        >
          {languages.map((l) => (
            <ToggleGroupItem key={l} value={l} lang={l} className="h-(--control) px-5">
              {LANGUAGE_LABELS[l]}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        {choice("find", t("setup.have"), t("setup.haveHint"))}
        {choice("none", t("setup.none"), t("setup.noneHint"))}
      </div>
    </AuthLayout>
  );
}

function NoServer() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  return (
    <AuthLayout title={t("setup.noneTitle")} hint={t("setup.noneBody")}>
      <div className="grid gap-6">
        <ol className="grid list-decimal gap-2 pl-5 text-sm">
          <li>{t("setup.noneStep1")}</li>
          <li>{t("setup.noneStep2")}</li>
          <li>{t("setup.noneStep3")}</li>
        </ol>
        <Button
          size="lg"
          className="h-11 rounded-full"
          onClick={() => navigate({ to: "/connect", search: { step: "find" } })}
        >
          {t("setup.installed")}
        </Button>
        <Button
          variant="outline"
          size="lg"
          className="h-11 rounded-full"
          onClick={() => void openLink(GUIDE)}
        >
          {t("setup.noneGuide")} <ExternalLink />
        </Button>
        <Back />
      </div>
    </AuthLayout>
  );
}

function Back({ onClick }: { onClick?: () => void }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const signedIn = useSession((s) => !!s.token);
  return (
    <Button
      variant="ghost"
      className="h-(--control) justify-self-start rounded-full"
      onClick={onClick ?? (() => navigate({ to: signedIn ? "/settings" : "/connect" }))}
    >
      <ArrowLeft /> {t("setup.back")}
    </Button>
  );
}

function Problem({ setup, onRetry }: { setup: Setup; onRetry?: () => void }) {
  const { t } = useTranslation();
  if (!setup.problem) return null;
  return (
    <div className="grid justify-items-start gap-3">
      <FieldError message={t(`setup.problem_${setup.problem}`)} />
      {onRetry && setup.problem !== "invalid" && (
        <Button variant="outline" className="h-(--control) rounded-full" onClick={onRetry}>
          {t("setup.tryAgain")}
        </Button>
      )}
    </div>
  );
}

/** Every way to the server on one page: the network, the camera, the keyboard. */
function Find({ setup, badLink }: { setup: Setup; badLink: boolean }) {
  const { t } = useTranslation();
  const adapter = useHomy().setup;
  const [value, setValue] = useState("");
  const [last, setLast] = useState<(() => void) | null>(null);
  const [cameraOff, setCameraOff] = useState(false);
  const [scanning, setScanning] = useState(false);
  const found = useFoundServers(!setup.checking);
  const servers = found.data ?? [];

  /** Runs a check, and keeps it for Try again. */
  const attempt = (run: () => void) => {
    setLast(() => run);
    run();
  };
  const choose = (s: FoundServer) =>
    attempt(() => void setup.check({ urls: s.urls, name: s.name }));
  const scan = async () => {
    setCameraOff(false);
    setScanning(true);
    try {
      const text = await adapter?.scan?.();
      if (text) attempt(() => void setup.checkInput(text));
    } catch {
      setCameraOff(true);
    } finally {
      setScanning(false);
    }
  };

  return (
    <AuthLayout title={t("setup.findTitle")}>
      {scanning && createPortal(<ScanFrame />, document.body)}
      <div className="grid gap-7">
        {badLink && <FieldError message={t("setup.linkBad")} />}
        {adapter?.find && (
          <section className="grid gap-3" aria-labelledby="setup-nearby">
            <h2 id="setup-nearby" className="font-medium">
              {t("setup.nearby")}
            </h2>
            {servers.length ? (
              <ul className="grid gap-2">
                {servers.map((s) => (
                  <li key={s.id} className="grid">
                    <Button
                      variant="outline"
                      className="h-auto min-h-14 justify-start gap-4 rounded-2xl px-4 py-2 text-left motion-safe:animate-in motion-safe:fade-in"
                      disabled={setup.checking}
                      onClick={() => choose(s)}
                    >
                      <Server className="size-5 text-muted-foreground" />
                      <span className="grid min-w-0 flex-1">
                        <span className="truncate font-medium">{s.name}</span>
                        <span className="truncate text-sm font-normal text-muted-foreground">
                          {hostOf(s.urls.at(-1) ?? "")}
                        </span>
                      </span>
                      <ChevronRight className="size-5 text-muted-foreground" />
                    </Button>
                  </li>
                ))}
              </ul>
            ) : found.data === null ? (
              <FieldError message={t("setup.problem_network_off")} />
            ) : (
              <p role="status" className="flex items-center gap-2 text-sm text-muted-foreground">
                <Loader2 className="size-4 shrink-0 animate-spin" />
                {found.isFetchedAfterMount ? t("setup.nobody") : t("setup.looking")}
              </p>
            )}
          </section>
        )}
        {adapter?.scan && (
          <div className="grid gap-2">
            <Button
              variant="outline"
              size="lg"
              className="h-11 rounded-full"
              disabled={setup.checking}
              onClick={() => void scan()}
            >
              <QrCode /> {t("setup.scan")}
            </Button>
            <p className="text-sm text-muted-foreground">{t("setup.scanHint")}</p>
            {cameraOff && <FieldError message={t("setup.cameraOff")} />}
          </div>
        )}
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            attempt(() => void setup.checkInput(value));
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor="server">{t("setup.address")}</Label>
            <Input
              id="server"
              inputMode="url"
              autoComplete="url"
              autoCapitalize="none"
              spellCheck={false}
              aria-describedby="server-hint"
              aria-invalid={setup.problem === "invalid"}
              value={value}
              onChange={(e) => setValue(e.target.value)}
              className="h-11 rounded-xl"
            />
            <p id="server-hint" className="text-sm text-muted-foreground">
              {t("setup.addressHint")}
            </p>
          </div>
          <Problem setup={setup} onRetry={last ?? undefined} />
          <Button type="submit" size="lg" className="h-11 rounded-full" disabled={setup.checking}>
            {setup.checking && <Loader2 className="animate-spin" />}
            {setup.checking ? t("setup.checking") : t("setup.next")}
          </Button>
        </form>
        <Back />
      </div>
    </AuthLayout>
  );
}

/** Over the camera, which shows through the page while it scans (`scanning` in index.css). */
function ScanFrame() {
  const { t } = useTranslation();
  return (
    <div
      role="dialog"
      aria-label={t("setup.scan")}
      className="scan-frame fixed inset-0 z-50 flex-col items-center justify-between gap-6 pt-[max(2rem,env(safe-area-inset-top))] pb-[max(2rem,env(safe-area-inset-bottom))]"
    >
      <p className="rounded-full bg-black/70 px-5 py-3 text-sm text-white">{t("setup.scanning")}</p>
      <div className="size-64 rounded-3xl border-4 border-white/90" />
      <Button
        autoFocus
        size="lg"
        className="h-11 rounded-full px-8"
        onClick={() => window.dispatchEvent(new Event(STOP_SCAN))}
      >
        {t("setup.stopScan")}
      </Button>
    </div>
  );
}

function Rows({ rows }: { rows: [string, ReactNode][] }) {
  return (
    <dl className="grid gap-3 text-sm">
      {rows.map(([label, value]) => (
        <div key={label} className="grid grid-cols-[7rem_minmax(0,1fr)] gap-3">
          <dt className="text-muted-foreground">{label}</dt>
          <dd className="font-medium break-words">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The last word is the member's: which server this is, and how it is reached. */
function Confirm({ setup }: { setup: Setup }) {
  const { t } = useTranslation();
  const { confirm, pending } = useConfirm();
  const signedIn = useSession((s) => !!s.token);
  const server = setup.checked;
  if (!server) return null;
  return (
    <AuthLayout title={t("setup.confirmTitle")}>
      <div className="grid gap-7">
        <Rows
          rows={[
            [t("setup.server"), serverName(server) ?? t("setup.unnamed")],
            ...(server.tunnel ? [] : ([[t("setup.where"), server.url]] as [string, string][])),
            [t("setup.how"), t(server.tunnel ? "remote.connect.viaTunnel" : "setup.direct")],
            [t("setup.version"), server.health.version],
          ]}
        />
        {signedIn && <p className="text-sm text-muted-foreground">{t("setup.signsOut")}</p>}
        <div className="grid gap-3">
          <Button
            autoFocus
            size="lg"
            className="h-11 rounded-full"
            disabled={pending}
            onClick={() => void confirm(setup, server)}
          >
            {pending && <Loader2 className="animate-spin" />}
            {t("setup.confirm")}
          </Button>
          <Button
            variant="outline"
            size="lg"
            className="h-11 rounded-full"
            disabled={pending}
            onClick={setup.reset}
          >
            {t("setup.other")}
          </Button>
        </div>
      </div>
    </AuthLayout>
  );
}

/** Opened by a link: nothing is contacted before the member says yes. */
function FromLink({
  setup,
  link,
  onClose,
}: {
  setup: Setup;
  link: ServerLink;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const signedIn = useSession((s) => !!s.token);
  const open = async () => {
    // What answers is shown once more, with its name.
    if (await setup.check(candidate(link))) onClose();
  };
  return (
    <AuthLayout title={t("setup.linkTitle")} hint={t("setup.linkHint")}>
      <div className="grid gap-7">
        <Rows rows={[[t("setup.where"), link.server ?? t("setup.linkCode")]]} />
        <Problem setup={setup} />
        <div className="grid gap-3">
          <Button
            size="lg"
            className="h-11 rounded-full"
            disabled={setup.checking}
            onClick={() => void open()}
          >
            {setup.checking && <Loader2 className="animate-spin" />}
            {setup.checking
              ? t("setup.checking")
              : t(setup.problem ? "setup.tryAgain" : "setup.next")}
          </Button>
          <Button
            variant="outline"
            size="lg"
            className="h-11 rounded-full"
            onClick={() => {
              setup.reset();
              if (signedIn) void navigate({ to: "/" });
              else void navigate({ to: "/connect", search: { step: "find" } });
            }}
          >
            {t("setup.stopScan")}
          </Button>
        </div>
      </div>
    </AuthLayout>
  );
}
