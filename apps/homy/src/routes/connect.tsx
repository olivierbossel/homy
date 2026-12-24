import {
  isPairingCode,
  normalizeServerUrl,
  probeServer,
  useHomy,
  useServerHealth,
  useSession,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { CheckCircle2, Loader2 } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function ConnectPage() {
  const { t } = useTranslation();
  const { session, remote } = useHomy();
  const navigate = useNavigate();
  const current = useSession((s) => s.serverUrl);
  const [value, setValue] = useState(current ?? "");
  const [probe, setProbe] = useState<string | null>(null);
  const [pairing, setPairing] = useState(false);
  const [pairError, setPairError] = useState<string | null>(null);
  const health = useServerHealth(probe);

  /** A pairing code: open the server's tunnel and use it. */
  const pair = async (code: string) => {
    setPairError(null);
    if (!remote) {
      setPairError(t("remote.connect.appsOnly"));
      return;
    }
    setPairing(true);
    try {
      const ticket = code.replace(/\s+/g, "");
      const url = await remote.open(ticket);
      if (!(await probeServer(url, 10_000))) throw new Error("unreachable");
      const s = session.getState();
      s.setRemoteTicket(ticket);
      s.setTunnelUrl(url);
      void navigate({ to: "/login" });
    } catch {
      setPairError(t("remote.connect.failed"));
    } finally {
      setPairing(false);
    }
  };

  const onSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const input = value.trim();
    if (!input) return;
    if (isPairingCode(input)) {
      void pair(input);
      return;
    }
    setPairError(null);
    setProbe(normalizeServerUrl(input));
  };

  useEffect(() => {
    if (health.isSuccess && probe) {
      const s = session.getState();
      s.setServerUrl(probe);
      // A different server: the pairing code of the previous one no longer applies.
      if (probe !== current) s.setRemoteTicket(null);
      s.setTunnelUrl(null);
      void navigate({ to: "/login" });
    }
  }, [health.isSuccess, probe, current, session, navigate]);

  const busy = health.isFetching || pairing;
  return (
    <AuthLayout title={t("auth.serverTitle")} hint={t("auth.serverHint")}>
      <form onSubmit={onSubmit} className="grid gap-5">
        <div className="grid gap-2">
          <Label htmlFor="server">{t("auth.serverUrl")}</Label>
          <Input
            id="server"
            inputMode="url"
            autoComplete="url"
            autoCapitalize="none"
            spellCheck={false}
            placeholder="homy.example.ch"
            value={value}
            onChange={(e) => setValue(e.target.value)}
            className="h-11 rounded-xl"
          />
          {remote && (
            <p className="text-sm text-muted-foreground">{t("remote.connect.orCode")}</p>
          )}
          {health.isError && !pairError && <FieldError message={t("auth.serverFail")} />}
          {pairError && <FieldError message={pairError} />}
          {health.isSuccess && (
            <p className="flex items-center gap-2 text-sm text-success">
              <CheckCircle2 className="size-4" />{" "}
              {t("auth.serverOk", { version: health.data.version })}
            </p>
          )}
        </div>
        <Button type="submit" size="lg" className="h-11 rounded-full" disabled={busy}>
          {busy && <Loader2 className="animate-spin" />}
          {pairing ? t("remote.connect.pairing") : t("auth.connect")}
        </Button>
      </form>
    </AuthLayout>
  );
}
