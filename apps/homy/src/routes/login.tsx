import { type LoginForm, loginSchema, useLogin, useSession } from "@homy/core";
import { Link, useNavigate } from "@tanstack/react-router";
import { Loader2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";

/** `stay`: another page asks to sign in and shows what it has once done. */
export function LoginPage({ stay = false }: { stay?: boolean }) {
  const { t } = useTranslation();
  const login = useLogin();
  const navigate = useNavigate();
  const server = useSession(
    (s) => s.serverUrl ?? (s.remoteTicket ? t("remote.connect.viaTunnel") : null),
  );
  const [form, setForm] = useState<LoginForm>({ email: "", password: "" });
  const [issues, setIssues] = useState<Record<string, string>>({});

  const onSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const parsed = loginSchema.safeParse(form);
    if (!parsed.success) {
      setIssues(
        Object.fromEntries(parsed.error.issues.map((i) => [String(i.path[0]), t(i.message)])),
      );
      return;
    }
    setIssues({});
    login.mutate(parsed.data, { onSuccess: () => !stay && navigate({ to: "/" }) });
  };

  return (
    <AuthLayout title={t("auth.loginTitle")} hint={server ?? undefined}>
      <form onSubmit={onSubmit} className="grid gap-5" noValidate>
        <div className="grid gap-2">
          <Label htmlFor="email">{t("auth.email")}</Label>
          <Input
            id="email"
            type="email"
            autoComplete="email"
            className="h-11 rounded-xl"
            value={form.email}
            onChange={(e) => setForm({ ...form, email: e.target.value })}
            aria-invalid={!!issues.email}
          />
          <FieldError message={issues.email} />
        </div>
        <div className="grid gap-2">
          <Label htmlFor="password">{t("auth.password")}</Label>
          <Input
            id="password"
            type="password"
            autoComplete="current-password"
            className="h-11 rounded-xl"
            value={form.password}
            onChange={(e) => setForm({ ...form, password: e.target.value })}
            aria-invalid={!!issues.password}
          />
          <FieldError message={issues.password} />
        </div>
        {login.isError && <FieldError message={errorMessage(login.error, t)} />}
        <Button type="submit" size="lg" className="h-11 rounded-full" disabled={login.isPending}>
          {login.isPending && <Loader2 className="animate-spin" />}
          {t("auth.signIn")}
        </Button>
        <div className="flex flex-wrap justify-between gap-x-4 text-sm">
          <Link
            to="/register"
            className="flex min-h-(--control-sm) items-center text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
          >
            {t("auth.noAccount")}
          </Link>
          <Link
            to="/connect"
            search={{ step: "find" }}
            className="flex min-h-(--control-sm) items-center text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
          >
            {t("auth.changeServer")}
          </Link>
        </div>
      </form>
    </AuthLayout>
  );
}
