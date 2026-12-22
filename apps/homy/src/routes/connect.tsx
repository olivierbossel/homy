import { normalizeServerUrl, useHomy, useServerHealth, useSession } from "@homy/core";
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
  const { session } = useHomy();
  const navigate = useNavigate();
  const current = useSession((s) => s.serverUrl);
  const [value, setValue] = useState(current ?? "");
  const [probe, setProbe] = useState<string | null>(null);
  const health = useServerHealth(probe);

  const onSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (value.trim()) setProbe(normalizeServerUrl(value));
  };

  useEffect(() => {
    if (health.isSuccess && probe) {
      session.getState().setServerUrl(probe);
      void navigate({ to: "/login" });
    }
  }, [health.isSuccess, probe, session, navigate]);

  return (
    <AuthLayout title={t("auth.serverTitle")} hint={t("auth.serverHint")}>
      <form onSubmit={onSubmit} className="grid gap-5">
        <div className="grid gap-2">
          <Label htmlFor="server">{t("auth.serverUrl")}</Label>
          <Input
            id="server"
            inputMode="url"
            autoComplete="url"
            placeholder="homy.example.ch"
            value={value}
            onChange={(e) => setValue(e.target.value)}
            className="h-11 rounded-xl"
          />
          {health.isError && <FieldError message={t("auth.serverFail")} />}
          {health.isSuccess && (
            <p className="flex items-center gap-2 text-sm text-success">
              <CheckCircle2 className="size-4" />{" "}
              {t("auth.serverOk", { version: health.data.version })}
            </p>
          )}
        </div>
        <Button type="submit" size="lg" className="h-11 rounded-full" disabled={health.isFetching}>
          {health.isFetching && <Loader2 className="animate-spin" />}
          {t("auth.connect")}
        </Button>
      </form>
    </AuthLayout>
  );
}
