import { type RegisterForm, registerSchema, useRegister } from "@homy/core";
import { Link, useNavigate } from "@tanstack/react-router";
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
  const [form, setForm] = useState<RegisterForm>({
    name: "",
    email: "",
    password: "",
    household_name: "",
    invite_code: "",
  });
  const [issues, setIssues] = useState<Partial<Record<Field, string>>>({});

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
    setIssues({});
    register.mutate(parsed.data, { onSuccess: () => navigate({ to: "/" }) });
  };

  return (
    <AuthLayout title={t("auth.registerTitle")} hint={t("auth.registerFirstHint")}>
      <form onSubmit={onSubmit} className="grid gap-4" noValidate>
        {field("name", t("auth.name"), "text", "name")}
        {field("email", t("auth.email"), "email", "email")}
        {field("password", t("auth.password"), "password", "new-password")}
        {field("household_name", t("auth.householdName"))}
        {field("invite_code", t("auth.inviteCode"))}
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
          className="text-sm text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
        >
          {t("auth.haveAccount")}
        </Link>
      </form>
    </AuthLayout>
  );
}
