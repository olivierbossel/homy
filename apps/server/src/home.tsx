import { buildServerLink, parseServerLog, type ServerLogLine } from "@homy/core";
import {
  Copy,
  DatabaseBackup,
  ExternalLink,
  Loader2,
  MoreHorizontal,
  Play,
  RotateCcw,
  ScrollText,
  Settings2,
  Square,
} from "lucide-react";
import QRCode from "qrcode";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { cn } from "@/lib/utils";
import { attempt } from "./app";
import { BackupsDialog } from "./backups";
import { LogLines, LogsDialog, OptionsDialog } from "./dialogs";
import { native, type Setup, type Status } from "./native";
import { UpdatePanel, useUpdate, VersionLine } from "./updates";

/** Whether the server still waits for its first account, asked while it does. */
function useFirstRun(status: Status) {
  const [firstRun, setFirstRun] = useState(false);
  const port = status.phase === "running" ? status.port : null;
  useEffect(() => {
    setFirstRun(false);
    if (!port || !status.first_run) return;
    setFirstRun(true);
    const timer = setInterval(() => {
      native.firstRun(port).then(
        (still) => {
          if (still) return;
          setFirstRun(false);
          clearInterval(timer);
        },
        // Busy or restarting: asked again.
        () => {},
      );
    }, 3000);
    return () => clearInterval(timer);
  }, [port, status.first_run]);
  return firstRun;
}

/** The seconds left until `at`, counted down. */
function useSecondsTo(at: number | null) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!at) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(timer);
  }, [at]);
  return at ? Math.max(0, Math.ceil((at - now) / 1000)) : null;
}

export function Home({
  setup,
  status,
  onSaved,
}: {
  setup: Setup;
  status: Status;
  onSaved: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState<"options" | "logs" | "backups" | null>(null);
  const update = useUpdate();
  const firstRun = useFirstRun(status);
  const seconds = useSecondsTo(status.restart_at);
  const { phase } = status;
  const running = phase === "running";
  const moving = phase === "starting" || phase === "stopping";
  const url = `http://localhost:${status.port}`;

  const reason = setup.error
    ? t("serverApp.reason_file", { file: setup.config })
    : phase === "failed"
      ? t(`serverApp.reason_${status.reason}`, { defaultValue: t("serverApp.reason_crashed") })
      : null;

  return (
    <div className="mx-auto grid min-h-dvh w-full max-w-2xl content-start gap-4 p-4 sm:p-6">
      <header className="flex items-center justify-between gap-3">
        <Logo />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="outline">
              <MoreHorizontal />
              {t("serverApp.more")}
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem disabled={!setup.options} onSelect={() => setOpen("options")}>
              <Settings2 />
              {t("serverApp.options")}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => setOpen("logs")}>
              <ScrollText />
              {t("serverApp.logs")}
            </DropdownMenuItem>
            <DropdownMenuItem disabled={!setup.options} onSelect={() => setOpen("backups")}>
              <DatabaseBackup />
              {t("serverApp.backups")}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </header>

      <main className="grid gap-4">
        <section className="panel grid gap-6 p-6 sm:p-8">
          <div role="status" className="grid gap-2">
            <h1 className="flex items-center gap-3 text-3xl font-light tracking-tight">
              {moving ? (
                <Loader2 className="size-6 animate-spin text-muted-foreground motion-reduce:animate-none" />
              ) : (
                <span
                  className={cn(
                    "size-3 shrink-0 rounded-full transition-colors",
                    running
                      ? "bg-success"
                      : phase === "failed" || setup.error
                        ? "bg-destructive"
                        : phase === "restarting"
                          ? "bg-warning"
                          : "bg-muted-foreground",
                  )}
                />
              )}
              {t(`serverApp.${setup.error ? "failed" : phase}`)}
            </h1>
            {reason && <p>{reason}</p>}
            {phase === "failed" && status.message && (
              <p className="text-sm break-words text-muted-foreground">{status.message}</p>
            )}
            {phase === "stopped" && !setup.error && (
              <p className="text-muted-foreground">{t("serverApp.stoppedHint")}</p>
            )}
            {phase === "restarting" && (
              // The countdown isn't read aloud each second.
              <p className="text-muted-foreground tabular-nums" aria-live="off">
                {t("serverApp.restartingIn", { seconds })}
              </p>
            )}
            {phase === "starting" && (
              <p className="text-muted-foreground">{t("serverApp.startingHint")}</p>
            )}
            {running && firstRun && (
              <p className="text-muted-foreground">
                {t("serverApp.createTitle")}. {t("serverApp.createHint")}
              </p>
            )}
          </div>
          <div className="flex flex-wrap gap-3">
            {running && (
              <Button onClick={() => attempt(t, () => native.open(url))}>
                <ExternalLink />
                {t(firstRun ? "serverApp.create" : "serverApp.open")}
              </Button>
            )}
            {(phase === "stopped" || phase === "failed" || phase === "restarting") && (
              <Button
                onClick={() =>
                  attempt(t, async () => {
                    await onSaved();
                    await native.start();
                  })
                }
              >
                <Play />
                {t(
                  phase === "restarting"
                    ? "serverApp.startNow"
                    : phase === "failed" || setup.error
                      ? "serverApp.tryAgain"
                      : "serverApp.start",
                )}
              </Button>
            )}
            {phase === "failed" && setup.options && (
              <Button variant="outline" onClick={() => setOpen("options")}>
                <Settings2 />
                {t("serverApp.options")}
              </Button>
            )}
            {running && (
              <Button variant="outline" onClick={() => attempt(t, native.restart)}>
                <RotateCcw />
                {t("serverApp.restart")}
              </Button>
            )}
            {(running || phase === "starting" || phase === "restarting") && (
              <Button variant="destructive" onClick={() => attempt(t, native.stop)}>
                <Square />
                {t("serverApp.stop")}
              </Button>
            )}
          </div>
        </section>
        {update && <UpdatePanel update={update} busy={status.backing_up} />}
        {(phase === "failed" || phase === "restarting") && <LogsEnd />}
        {running && <Reach status={status} />}
      </main>
      {update && <VersionLine update={update} />}

      {setup.options && (
        <OptionsDialog
          open={open === "options"}
          options={setup.options}
          updates={!!update?.in_place}
          onClose={() => setOpen(null)}
          onSaved={onSaved}
        />
      )}
      <LogsDialog open={open === "logs"} onClose={() => setOpen(null)} />
      <BackupsDialog open={open === "backups"} status={status} onClose={() => setOpen(null)} />
    </div>
  );
}

/** The last lines of the logs, under a failure. */
function LogsEnd() {
  const { t } = useTranslation();
  const [lines, setLines] = useState<ServerLogLine[]>([]);
  useEffect(() => {
    void native.logs().then((all) => setLines(parseServerLog(all).slice(-12)));
  }, []);
  if (!lines.length) return null;
  return (
    <Part title={t("serverApp.logsEnd")} hint={t("serverApp.logsEndHint")}>
      <LogLines lines={lines} />
    </Part>
  );
}

/** What this computer calls itself: no use to another device. */
const isLocal = (url: string) => /^http:\/\/(localhost|127\.|\[::1\])/.test(url);

/** How the others get here: a code for the apps, and the addresses. */
function Reach({ status }: { status: Status }) {
  const { t } = useTranslation();
  const outside = status.addresses.filter((a) => !isLocal(a));
  const code = status.tunnel.ticket ?? undefined;
  const link = outside[0] || code ? buildServerLink({ server: outside[0], code }) : null;
  const [qr, setQr] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setQr(null);
    if (link)
      QRCode.toString(link, { type: "svg", margin: 1, errorCorrectionLevel: "L" }).then(
        (svg) => current && setQr(svg),
        () => {},
      );
    return () => {
      current = false;
    };
  }, [link]);

  return (
    <>
      {link && (
        <Part title={t("serverApp.phones")} hint={t("serverApp.phonesHint")}>
          <div className="flex flex-wrap items-center gap-6">
            {qr && (
              <div
                role="img"
                aria-label={t("serverApp.qr")}
                data-link={link}
                className="size-48 shrink-0 rounded-xl bg-white p-2 [&_svg]:size-full"
                // biome-ignore lint/security/noDangerouslySetInnerHtml: SVG made by the qrcode library from the link
                dangerouslySetInnerHTML={{ __html: qr }}
              />
            )}
            {code && (
              <div className="grid min-w-48 flex-1 gap-2">
                <p className="text-sm font-medium">{t("serverApp.code")}</p>
                <p className="line-clamp-3 font-mono text-xs break-all text-muted-foreground">
                  {code}
                </p>
                <CopyButton text={code} label={t("serverApp.code")} />
              </div>
            )}
          </div>
        </Part>
      )}
      <Part
        title={t("serverApp.addresses")}
        hint={t(outside.length ? "serverApp.addressesHint" : "serverApp.onlyHere")}
      >
        <ul className="grid gap-2">
          {status.addresses.map((address) => (
            <li key={address} className="flex items-center justify-between gap-3">
              <span className="min-w-0 break-all">{address}</span>
              <CopyButton text={address} label={address} />
            </li>
          ))}
        </ul>
      </Part>
    </>
  );
}

function Part({ title, hint, children }: { title: string; hint: string; children: ReactNode }) {
  return (
    <section className="panel grid gap-4 p-6 sm:p-8">
      <div>
        <h2 className="text-base font-medium">{title}</h2>
        <p className="text-sm text-muted-foreground">{hint}</p>
      </div>
      {children}
    </section>
  );
}

function CopyButton({ text, label }: { text: string; label: string }) {
  const { t } = useTranslation();
  return (
    <Button
      variant="outline"
      size="sm"
      className="justify-self-start"
      aria-label={`${t("serverApp.copy")} ${label}`}
      onClick={() =>
        attempt(t, async () => {
          await navigator.clipboard.writeText(text);
          toast.success(t("serverApp.copied"));
        })
      }
    >
      <Copy />
      {t("serverApp.copy")}
    </Button>
  );
}
