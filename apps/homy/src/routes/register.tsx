import {
  baseUrl,
  type RegisterForm,
  registerSchema,
  useRegister,
  useServerHealth,
  useSession,
} from "@homy/core";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { Loader2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";

type Field = keyof RegisterForm;

export function RegisterPage() {
  const { t } = useTranslation();
  const register = useRegister();
  const navigate = useNavigate();
  const { invite } = useSearch({ strict: false }) as { invite?: string };
  const [form, setForm] = useState<RegisterForm>({
    name: "",
    email: "",
    password: "",
    household_name: "",
    // From the link or QR code that set the app up.
    invite_code: invite ?? "",
  });
  const [issues, setIssues] = useState<Partial<Record<Field, string>>>({});
  const server = useSession(baseUrl);
  const health = useServerHealth(server).data;
  const firstRun = health?.first_run ?? false;
  // Invite only: no household of one's own, the code is required.
  const inviteOnly = !firstRun && health?.signup === "invite_only";

  const field = (name: Field, label: string, type = "text", autoComplete?: string) => (
    <div className="grid gap-2">
      <Label htmlFor={name}>{label}</Label>
      <Input
        id={name}
        type={type}
        autoComplete={autoComplete}
        className="h-11 rounded-xl"
        value={form[name] ?? ""}
        aria-invalid={!!issues[name]}
        onChange={(e) => setForm({ ...form, [name]: e.target.value })}
      />
      <FieldError message={issues[name]} />
    </div>
  );

  const onSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const parsed = registerSchema.safeParse(form);
    if (!parsed.success) {
      setIssues(
        Object.fromEntries(parsed.error.issues.map((i) => [String(i.path[0]), t(i.message)])),
      );
      return;
    }
    if (inviteOnly && !parsed.data.invite_code) {
      setIssues({ invite_code: t("validation.required") });
      return;
    }
    setIssues({});
    register.mutate(parsed.data, { onSuccess: () => navigate({ to: "/" }) });
  };

  return (
    <AuthLayout
      title={t("auth.registerTitle")}
      hint={
        firstRun
          ? t("auth.registerFirstHint")
          : inviteOnly
            ? t("auth.registerInviteHint")
            : t("auth.registerHint")
      }
    >
      <form onSubmit={onSubmit} className="grid gap-4" noValidate>
        {field("name", t("auth.name"), "text", "name")}
        {field("email", t("auth.email"), "email", "email")}
        {field("password", t("auth.password"), "password", "new-password")}
        {!inviteOnly && field("household_name", t("auth.householdName"))}
        {!firstRun &&
          field("invite_code", inviteOnly ? t("auth.inviteCodeRequired") : t("auth.inviteCode"))}
        {register.isError && <FieldError message={errorMessage(register.error, t)} />}
        <Button
          type="submit"
          size="lg"
          className="mt-1 h-11 rounded-full"
          disabled={register.isPending}
        >
          {register.isPending && <Loader2 className="animate-spin" />}
          {t("auth.signUp")}
        </Button>
        <Link
          to="/login"
          className="flex min-h-(--control-sm) items-center text-sm text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
        >
          {t("auth.haveAccount")}
        </Link>
      </form>
    </AuthLayout>
  );
}
