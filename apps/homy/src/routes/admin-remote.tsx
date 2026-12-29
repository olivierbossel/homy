import {
  caddyConfig,
  hostOf,
  nginxConfig,
  type Schemas,
  useAppLink,
  useRemoteAccess,
  useRemoteCheck,
  useUpdateRemoteAccess,
} from "@homy/core";
import {
  CheckCircle2,
  CircleDashed,
  Copy,
  Globe,
  Home,
  Loader2,
  Smartphone,
  XCircle,
} from "lucide-react";
import QRCode from "qrcode";
import { type FormEvent, type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";

type Overview = Schemas["RemoteOverview"];

/** Installation → Remote access: how members reach Homy away from home, and how to set it up. */
export function RemoteAccessPanel() {
  const { t } = useTranslation();
  const [poll, setPoll] = useState(false);
  const { data } = useRemoteAccess({ poll });
  // Poll while the tunnel connects to its relay.
  useEffect(() => {
    const s = data?.settings;
    setPoll(
      !!s?.tunnel_enabled &&
        s.relay_mode !== "disabled" &&
        !(data?.tunnel.running && data.tunnel.relay_connected),
    );
  }, [data]);
  if (!data)
    return (
      <section className="panel max-w-3xl p-(--panel-pad)">
        <div className="grid gap-2">
          <Skeleton className="h-10" />
          <Skeleton className="h-10" />
        </div>
      </section>
    );
  return (
    <div className="grid gap-4" data-testid="remote-access">
      <section className="panel grid max-w-3xl gap-4 p-(--panel-pad)">
        <div className="grid gap-1">
          <h2 className="text-lg font-medium">{t("remote.title")}</h2>
          <p className="text-sm text-muted-foreground">{t("remote.hint")}</p>
        </div>
        <Summary data={data} />
      </section>
      <TunnelPanel data={data} />
      <DomainPanel data={data} />
    </div>
  );
}

function SummaryRow({
  icon,
  title,
  detail,
  on,
  testId,
}: {
  icon: ReactNode;
  title: string;
  detail: string;
  on: boolean;
  testId: string;
}) {
  const { t } = useTranslation();
  return (
    <li className="flex items-start gap-3" data-testid={testId}>
      <span className="mt-0.5 text-muted-foreground [&_svg]:size-5">{icon}</span>
      <div className="grid min-w-0 flex-1 gap-0.5">
        <span className="font-medium">{title}</span>
        <span className="text-sm text-muted-foreground">{detail}</span>
      </div>
      <Badge variant={on ? "default" : "secondary"}>
        {on ? t("remote.summary.ready") : t("remote.summary.notSet")}
      </Badge>
    </li>
  );
}

/** How members reach Homy right now. */
function Summary({ data }: { data: Overview }) {
  const { t } = useTranslation();
  const { settings, tunnel } = data;
  const tunnelReady =
    tunnel.running && (settings.relay_mode === "disabled" || tunnel.relay_connected);
  return (
    <ul className="grid gap-4">
      <SummaryRow
        icon={<Home />}
        title={t("remote.summary.home")}
        detail={t("remote.summary.homeDetail")}
        on
        testId="summary-home"
      />
      <SummaryRow
        icon={<Smartphone />}
        title={t("remote.summary.apps")}
        detail={
          tunnelReady
            ? t("remote.summary.appsOn")
            : tunnel.running
              ? t("remote.summary.appsConnecting")
              : t("remote.summary.appsOff")
        }
        on={tunnelReady}
        testId="summary-apps"
      />
      <SummaryRow
        icon={<Globe />}
        title={t("remote.summary.web")}
        detail={
          settings.public_url
            ? t("remote.summary.webOn", { url: settings.public_url })
            : t("remote.summary.webOff")
        }
        on={!!settings.public_url}
        testId="summary-web"
      />
    </ul>
  );
}

function useSave() {
  const { t } = useTranslation();
  const update = useUpdateRemoteAccess();
  const save = (body: Schemas["UpdateRemoteSettings"], done?: () => void) =>
    update.mutate(body, {
      onSuccess: () => {
        toast.success(t("admin.saved"));
        done?.();
      },
      onError: (err) => toast.error(errorMessage(err, t)),
    });
  return { save, pending: update.isPending };
}

/** A block of text to paste somewhere, with a copy button. */
function CodeBlock({ label, value, testId }: { label: string; value: string; testId?: string }) {
  const { t } = useTranslation();
  return (
    <div className="grid gap-2">
      <div className="flex items-center justify-between gap-2">
        <Label>{label}</Label>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="rounded-full"
          onClick={() =>
            void navigator.clipboard?.writeText(value).then(() => toast.success(t("remote.copied")))
          }
        >
          <Copy /> {t("remote.copy")}
        </Button>
      </div>
      <pre
        className="max-h-96 overflow-auto rounded-xl bg-secondary p-3 text-xs leading-relaxed"
        data-testid={testId}
      >
        <code>{value}</code>
      </pre>
    </div>
  );
}

/** The built-in tunnel: on or off, its relay, its status and the pairing code. */
function TunnelPanel({ data }: { data: Overview }) {
  const { t } = useTranslation();
  const { settings, tunnel } = data;
  const { save, pending } = useSave();
  const [relayUrl, setRelayUrl] = useState(settings.relay_url ?? "");
  const [customOpen, setCustomOpen] = useState(settings.relay_mode === "custom");
  const link = useAppLink(undefined, tunnel.ticket ?? null);
  const [qr, setQr] = useState<string | null>(null);

  useEffect(() => {
    setQr(null);
    if (!tunnel.ticket || !link) return;
    QRCode.toString(link, { type: "svg", margin: 1, errorCorrectionLevel: "L" })
      .then(setQr)
      .catch(() => setQr(null));
  }, [tunnel.ticket, link]);

  const relayValue = customOpen ? "custom" : settings.relay_mode;
  const status = !tunnel.running
    ? tunnel.error
      ? { tone: "bad", text: t("remote.tunnel.failed", { error: tunnel.error }) }
      : null
    : settings.relay_mode === "disabled"
      ? { tone: "ok", text: t("remote.tunnel.direct") }
      : tunnel.relay_connected
        ? {
            tone: "ok",
            text: t("remote.tunnel.connected", { relay: hostOf(tunnel.relay_url ?? "") }),
          }
        : {
            tone: "wait",
            text: tunnel.error
              ? t("remote.tunnel.relayError", { error: tunnel.error })
              : t("remote.tunnel.connecting"),
          };

  return (
    <section className="panel grid max-w-3xl gap-6 p-(--panel-pad)" data-testid="tunnel-panel">
      <div className="flex items-start justify-between gap-4">
        <div className="grid gap-1">
          <h2 className="text-lg font-medium">{t("remote.tunnel.title")}</h2>
          <p className="text-sm text-muted-foreground">{t("remote.tunnel.hint")}</p>
        </div>
        <Switch
          checked={settings.tunnel_enabled}
          disabled={pending}
          aria-label={t("remote.tunnel.enable")}
          onCheckedChange={(v) => save({ tunnel_enabled: v })}
        />
      </div>

      {status && (
        <p
          className={`flex items-center gap-2 text-sm ${
            status.tone === "ok"
              ? "text-success"
              : status.tone === "bad"
                ? "text-destructive"
                : "text-muted-foreground"
          }`}
          data-testid="tunnel-status"
        >
          {status.tone === "ok" ? (
            <CheckCircle2 className="size-4 shrink-0" />
          ) : status.tone === "bad" ? (
            <XCircle className="size-4 shrink-0" />
          ) : (
            <Loader2 className="size-4 shrink-0 animate-spin" />
          )}
          {status.text}
        </p>
      )}

      {tunnel.ticket && (
        <div className="grid gap-4 rounded-2xl border p-4 sm:grid-cols-[auto_1fr] sm:items-start">
          {qr && (
            <div
              role="img"
              aria-label={t("remote.tunnel.qr")}
              className="size-44 justify-self-center rounded-2xl bg-white p-2 [&_svg]:size-full"
              // biome-ignore lint/security/noDangerouslySetInnerHtml: SVG made by the qrcode library from the code
              dangerouslySetInnerHTML={{ __html: qr }}
            />
          )}
          <div className="grid min-w-0 gap-3">
            <div className="grid gap-1">
              <h3 className="font-medium">{t("remote.tunnel.pairTitle")}</h3>
              <ol className="list-decimal space-y-1 pl-5 text-sm text-muted-foreground">
                <li>{t("remote.tunnel.pairStep1")}</li>
                <li>{t("remote.tunnel.pairStep2")}</li>
                <li>{t("remote.tunnel.pairStep3")}</li>
              </ol>
            </div>
            <CodeBlock
              label={t("remote.tunnel.code")}
              value={tunnel.ticket}
              testId="pairing-code"
            />
          </div>
        </div>
      )}

      <div className="grid gap-2">
        <Label htmlFor="relay-mode">{t("remote.tunnel.relay")}</Label>
        <Select
          value={relayValue}
          disabled={pending}
          onValueChange={(v) => {
            if (v === "custom") {
              setCustomOpen(true);
              return;
            }
            setCustomOpen(false);
            save({ relay_mode: v as Schemas["RelayMode"] });
          }}
        >
          <SelectTrigger id="relay-mode" className="h-11 w-full rounded-xl">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="default">{t("remote.tunnel.relayDefault")}</SelectItem>
            <SelectItem value="custom">{t("remote.tunnel.relayCustom")}</SelectItem>
            <SelectItem value="disabled">{t("remote.tunnel.relayDisabled")}</SelectItem>
          </SelectContent>
        </Select>
        <p className="text-sm text-muted-foreground">
          {t(`remote.tunnel.relayHint_${relayValue}`)}
        </p>
        {customOpen && (
          <form
            className="flex flex-wrap gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              save({ relay_mode: "custom", relay_url: relayUrl.trim() || null });
            }}
          >
            <Input
              aria-label={t("remote.tunnel.relayUrl")}
              placeholder="https://relay.example.org"
              inputMode="url"
              spellCheck={false}
              value={relayUrl}
              onChange={(e) => setRelayUrl(e.target.value)}
              className="h-11 min-w-0 flex-1 rounded-xl"
            />
            <Button type="submit" className="h-11 rounded-full px-5" disabled={pending}>
              {t("remote.save")}
            </Button>
          </form>
        )}
      </div>

      <div className="grid gap-1 text-sm text-muted-foreground">
        <h3 className="font-medium text-foreground">{t("remote.tunnel.goodToKnow")}</h3>
        <ul className="list-disc space-y-1 pl-5">
          <li>{t("remote.tunnel.privacy")}</li>
          <li>{t("remote.tunnel.appsOnly")}</li>
          <li>{t("remote.tunnel.backup")}</li>
          <li>{t("remote.tunnel.fair")}</li>
        </ul>
      </div>
    </section>
  );
}

const stepIcon = {
  ok: <CheckCircle2 className="size-4 shrink-0 text-success" />,
  failed: <XCircle className="size-4 shrink-0 text-destructive" />,
  skipped: <CircleDashed className="size-4 shrink-0 text-muted-foreground" />,
} as const;

/** The owner's domain: the address, a check, and the setup guides. */
function DomainPanel({ data }: { data: Overview }) {
  const { t } = useTranslation();
  const { settings } = data;
  const { save, pending } = useSave();
  const check = useRemoteCheck();
  const [domain, setDomain] = useState(settings.public_url ?? "");
  const [upstream, setUpstream] = useState(`127.0.0.1:${data.port}`);
  useEffect(() => setDomain(settings.public_url ?? ""), [settings.public_url]);

  const onSave = (e: FormEvent) => {
    e.preventDefault();
    save({ public_url: domain.trim() || null });
  };
  const example = settings.public_url ?? "https://homy.example.org";
  const host = hostOf(example);

  return (
    <section className="panel grid max-w-3xl gap-6 p-(--panel-pad)" data-testid="domain-panel">
      <div className="grid gap-1">
        <h2 className="text-lg font-medium">{t("remote.domain.title")}</h2>
        <p className="text-sm text-muted-foreground">{t("remote.domain.hint")}</p>
      </div>

      <form className="grid gap-2" onSubmit={onSave}>
        <div className="flex flex-wrap items-center gap-2">
          <Label htmlFor="public-url" className="flex-1">
            {t("remote.domain.address")}
          </Label>
          {settings.public_url_from_env && (
            <Badge variant="secondary">{t("remote.domain.fromEnv")}</Badge>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          <Input
            id="public-url"
            placeholder="homy.example.org"
            inputMode="url"
            autoComplete="url"
            spellCheck={false}
            value={domain}
            onChange={(e) => setDomain(e.target.value)}
            className="h-11 min-w-0 flex-1 rounded-xl"
          />
          <Button type="submit" className="h-11 rounded-full px-5" disabled={pending}>
            {pending && <Loader2 className="animate-spin" />}
            {t("remote.save")}
          </Button>
          {settings.public_url && !settings.public_url_from_env && (
            <Button
              type="button"
              variant="destructive-ghost"
              className="h-11 rounded-full"
              disabled={pending}
              onClick={() => save({ public_url: null })}
            >
              {t("remote.domain.clear")}
            </Button>
          )}
        </div>
        <p className="text-sm text-muted-foreground">{t("remote.domain.addressHint")}</p>
      </form>

      {settings.public_url && (
        <div className="grid gap-3">
          <div className="flex flex-wrap items-center gap-3">
            <Button
              type="button"
              variant="secondary"
              className="h-(--control-sm) rounded-full px-5"
              disabled={check.isPending}
              onClick={() => check.mutate()}
            >
              {check.isPending && <Loader2 className="animate-spin" />}
              {t("remote.domain.check")}
            </Button>
            <span className="text-sm text-muted-foreground">{t("remote.domain.checkHint")}</span>
          </div>
          {check.data && check.data.public_url === settings.public_url && (
            <ul className="grid gap-2" data-testid="check-steps">
              {check.data.steps.map((s) => (
                <li key={s.id} className="flex items-start gap-2 text-sm" data-status={s.status}>
                  <span className="mt-0.5">{stepIcon[s.status]}</span>
                  <div className="grid min-w-0">
                    <span>{t(`remote.domain.step_${s.id}`)}</span>
                    {s.status === "failed" && (
                      <span className="text-muted-foreground">
                        {t(`remote.domain.fix_${s.id}`)}
                        {s.detail && (
                          <span className="block break-all text-xs opacity-80">{s.detail}</span>
                        )}
                      </span>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}

      <div className="grid gap-1 text-sm text-muted-foreground">
        <h3 className="font-medium text-foreground">{t("remote.domain.needs")}</h3>
        <ul className="list-disc space-y-1 pl-5">
          <li>{t("remote.domain.needBrowser")}</li>
          <li>{t("remote.domain.needSignIn")}</li>
          <li>{t("remote.domain.needWhatsapp")}</li>
          <li>{t("remote.domain.needCalendars")}</li>
          <li>{t("remote.domain.needAgents")}</li>
        </ul>
      </div>

      <div className="grid gap-3">
        <h3 className="font-medium">{t("remote.guide.title")}</h3>
        <Tabs defaultValue="nginx" className="min-w-0 gap-4">
          <TabsList className="w-fit max-w-full justify-start overflow-x-auto rounded-full bg-secondary p-1 ring-1 ring-border [scrollbar-width:none]">
            <TabsTrigger value="nginx" className="shrink-0">
              nginx
            </TabsTrigger>
            <TabsTrigger value="caddy" className="shrink-0">
              Caddy
            </TabsTrigger>
            <TabsTrigger value="tunnels" className="shrink-0">
              {t("remote.guide.noPorts")}
            </TabsTrigger>
          </TabsList>

          <TabsContent value="nginx" className="grid gap-4">
            <ol className="list-decimal space-y-2 pl-5 text-sm">
              <li>{t("remote.guide.dns", { host })}</li>
              <li>{t("remote.guide.ports")}</li>
              <li>
                {t("remote.guide.certbot")}
                <code className="mt-1 block rounded-lg bg-secondary px-2 py-1 text-xs break-all">
                  sudo certbot certonly --nginx -d {host}
                </code>
              </li>
              <li>{t("remote.guide.nginxPaste")}</li>
              <li>{t("remote.guide.saveHere")}</li>
            </ol>
            <div className="grid gap-2">
              <Label htmlFor="upstream">{t("remote.guide.upstream")}</Label>
              <Input
                id="upstream"
                spellCheck={false}
                value={upstream}
                onChange={(e) => setUpstream(e.target.value)}
                className="h-(--control-sm) rounded-xl font-mono text-sm"
              />
              <p className="text-sm text-muted-foreground">{t("remote.guide.upstreamHint")}</p>
            </div>
            <CodeBlock
              label={`/etc/nginx/sites-available/${host}`}
              testId="nginx-config"
              value={nginxConfig({
                publicUrl: example,
                upstream: upstream.trim() || `127.0.0.1:${data.port}`,
                maxRequestBytes: data.max_request_bytes,
              })}
            />
          </TabsContent>

          <TabsContent value="caddy" className="grid gap-4">
            <div className="grid gap-2 text-sm">
              <h4 className="font-medium">{t("remote.guide.caddyBuiltIn")}</h4>
              <p className="text-muted-foreground">{t("remote.guide.caddyBuiltInHint")}</p>
              <code className="block rounded-lg bg-secondary px-2 py-1 text-xs break-all">
                docker compose --profile https up -d
              </code>
            </div>
            <div className="grid gap-2 text-sm">
              <h4 className="font-medium">{t("remote.guide.caddyOwn")}</h4>
              <p className="text-muted-foreground">{t("remote.guide.caddyOwnHint")}</p>
            </div>
            <CodeBlock
              label="Caddyfile"
              testId="caddy-config"
              value={caddyConfig({ publicUrl: example, upstream: `127.0.0.1:${data.port}` })}
            />
          </TabsContent>

          <TabsContent value="tunnels" className="grid gap-4 text-sm">
            <p className="text-muted-foreground">{t("remote.guide.noPortsHint")}</p>
            <div className="grid gap-2">
              <h4 className="font-medium">Cloudflare Tunnel</h4>
              <p className="text-muted-foreground">{t("remote.guide.cloudflare")}</p>
              <pre className="overflow-x-auto rounded-lg bg-secondary px-2 py-1 text-xs">
                <code>
                  {[
                    "cloudflared tunnel login",
                    "cloudflared tunnel create homy",
                    `cloudflared tunnel route dns homy ${host}`,
                    `cloudflared tunnel run --url http://127.0.0.1:${data.port} homy`,
                  ].join("\n")}
                </code>
              </pre>
            </div>
            <div className="grid gap-2">
              <h4 className="font-medium">Tailscale Funnel</h4>
              <p className="text-muted-foreground">{t("remote.guide.tailscale")}</p>
              <code className="block rounded-lg bg-secondary px-2 py-1 text-xs break-all">
                tailscale funnel {data.port}
              </code>
            </div>
          </TabsContent>
        </Tabs>
      </div>
    </section>
  );
}
