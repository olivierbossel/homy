import { ApiError } from "@homy/core";
import { Link2Off, Lock } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";

/** What unlocking a link gave, kept for this tab. */
export function useGrant(key: string): [string | null, (grant: string) => void] {
  const [grant, setGrant] = useState<string | null>(() => sessionStorage.getItem(key));
  return [
    grant,
    (g) => {
      sessionStorage.setItem(key, g);
      setGrant(g);
    },
  ];
}

/** What stands before a link's page: it loads, it doesn't work any more, or it asks its password. */
export function LinkGate<T extends { locked: boolean }>({
  module,
  title,
  info,
  onPassword,
  onGrant,
  children,
}: {
  module: "contacts" | "calendar" | "files" | "todo";
  /** Over the password; what is shared stays unsaid. */
  title: string;
  info: { isPending: boolean; isError: boolean; data?: T };
  /** Resolves to the grant. */
  onPassword: (password: string) => Promise<string>;
  onGrant: (grant: string) => void;
  children: (info: T) => ReactNode;
}) {
  const { t } = useTranslation();
  if (info.isPending) {
    return (
      <div className="grid min-h-dvh place-items-center p-4">
        <Skeleton className="h-64 w-full max-w-md rounded-3xl" />
      </div>
    );
  }
  if (info.isError || !info.data) {
    return (
      <AuthLayout title={t("share.goneTitle")} hint={t("share.gone")}>
        <div className="tile size-12" style={tileStyle(module)}>
          <Link2Off className="size-6" />
        </div>
      </AuthLayout>
    );
  }
  if (info.data.locked) return <Unlock title={title} onPassword={onPassword} onGrant={onGrant} />;
  return children(info.data);
}

function Unlock({
  title,
  onPassword,
  onGrant,
}: {
  title: string;
  onPassword: (password: string) => Promise<string>;
  onGrant: (grant: string) => void;
}) {
  const { t } = useTranslation();
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  return (
    <AuthLayout title={title} hint={t("share.locked")}>
      <form
        className="grid gap-4"
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          setError(undefined);
          try {
            onGrant(await onPassword(password));
          } catch (err) {
            setError(
              err instanceof ApiError && err.status === 401
                ? t("share.wrongPassword")
                : err instanceof ApiError && err.status === 429
                  ? t("share.tooManyTries")
                  : t("errors.generic"),
            );
          } finally {
            setBusy(false);
          }
        }}
      >
        <div className="grid gap-2">
          <Label htmlFor="link-pw">{t("share.password")}</Label>
          <Input
            id="link-pw"
            type="password"
            autoFocus
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <FieldError message={error} />
        <Button type="submit" className="h-11 rounded-full" disabled={busy || !password}>
          <Lock />
          {t("share.open")}
        </Button>
      </form>
    </AuthLayout>
  );
}
