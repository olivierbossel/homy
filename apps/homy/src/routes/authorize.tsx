import {
  ApiError,
  authorizeRequest,
  useAgentRequest,
  useAllowAgent,
  useHouseholdSync,
  useMe,
  useSession,
  useSwitchHousehold,
} from "@homy/core";
import { Navigate } from "@tanstack/react-router";
import { Loader2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout, FieldError } from "@/components/auth-layout";
import { Button } from "@/components/ui/button";
import { Label, Legend } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { LoginPage } from "@/routes/login";
import { NoHouseholdPage } from "@/routes/no-household";

/** Where an AI agent sends the member to be allowed. Signing in stays at this address. */
export function AuthorizePage() {
  const hydrated = useSession((s) => s.hydrated);
  const server = useSession((s) => s.serverUrl ?? s.remoteTicket);
  const token = useSession((s) => s.token);
  if (!hydrated) return null;
  if (!server) return <Navigate to="/connect" />;
  if (!token) return <LoginPage stay />;
  return <Consent />;
}

function Consent() {
  const { t } = useTranslation();
  const [request] = useState(() => authorizeRequest(window.location.search));
  const { stale } = useHouseholdSync();
  const me = useMe();
  const agent = useAgentRequest(request);
  const allow = useAllowAgent();
  const switchTo = useSwitchHousehold();
  const [read, setRead] = useState(true);
  const [write, setWrite] = useState(false);
  const [remove, setRemove] = useState(false);
  const [logs, setLogs] = useState(false);

  if (stale || me.isPending) return null;
  if (me.data && !me.data.current_household_id) return <NoHouseholdPage />;
  if (!request || agent.error || me.error) {
    const error = agent.error ?? me.error;
    return (
      <AuthLayout title={t("agents.cannotTitle")}>
        <FieldError
          message={error instanceof ApiError ? errorMessage(error, t) : t("agents.cannotHint")}
        />
      </AuthLayout>
    );
  }
  const a = agent.data;
  if (!a) return null;
  const canWrite = write && read && a.may_write;
  const canDelete = remove && canWrite;
  const canLogs = logs && a.may_read_logs;
  const rights = [
    { id: "read", on: read, set: setRead, off: false },
    ...(a.may_write ? [{ id: "write", on: canWrite, set: setWrite, off: !read }] : []),
    ...(a.may_write ? [{ id: "delete", on: canDelete, set: setRemove, off: !canWrite }] : []),
    ...(a.may_read_logs ? [{ id: "logs", on: canLogs, set: setLogs, off: false }] : []),
  ] as const;
  const busy = allow.isPending || allow.isSuccess;

  return (
    <AuthLayout title={t("agents.title", { name: a.name })}>
      <form
        className="grid gap-6"
        onSubmit={(e) => {
          e.preventDefault();
          allow.mutate(
            {
              request,
              can_read: read,
              can_write: canWrite,
              can_delete: canDelete,
              can_logs: canLogs,
            },
            { onSuccess: (r) => window.location.assign(r.redirect_url) },
          );
        }}
      >
        <div className="grid gap-1 rounded-2xl bg-accent/50 p-4">
          <p className="text-sm text-muted-foreground">{t("agents.returnsTo")}</p>
          <p className="font-medium break-all">
            {a.local ? t("agents.thisComputer") : a.returns_to}
          </p>
          <p className="text-sm text-muted-foreground text-pretty">{t("agents.nameWarning")}</p>
        </div>

        {me.data && me.data.households.length > 1 && (
          <div className="grid gap-2">
            <Label htmlFor="agent-household">{t("agents.household")}</Label>
            <Select value={me.data.current_household_id ?? ""} onValueChange={switchTo}>
              <SelectTrigger id="agent-household" className="h-11 w-full rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {me.data.households.map((h) => (
                  <SelectItem key={h.id} value={h.id}>
                    {h.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        )}

        <fieldset className="grid gap-4">
          <Legend className="mb-3">{t("agents.may")}</Legend>
          {rights.map((r) => (
            <div key={r.id} className="flex items-start gap-4">
              <div className="min-w-0 flex-1">
                <Label variant="choice" htmlFor={`agent-${r.id}`}>
                  {t(`agents.${r.id}`)}
                </Label>
                <p
                  id={`agent-${r.id}-hint`}
                  className="mt-1 text-sm text-muted-foreground text-pretty"
                >
                  {t(`agents.${r.id}Hint`)}
                </p>
              </div>
              <Switch
                id={`agent-${r.id}`}
                aria-describedby={`agent-${r.id}-hint`}
                checked={r.on}
                disabled={r.off}
                onCheckedChange={r.set}
              />
            </div>
          ))}
        </fieldset>

        <p className="text-sm text-muted-foreground text-pretty">{t("agents.neverMore")}</p>
        {allow.error && <FieldError message={errorMessage(allow.error, t)} />}
        <div className="grid gap-2 sm:grid-cols-2">
          <Button
            type="button"
            variant="destructive"
            className="h-11 rounded-full"
            disabled={busy}
            onClick={() => window.location.assign(a.refuse_url)}
          >
            {t("agents.refuse")}
          </Button>
          <Button
            type="submit"
            className="h-11 rounded-full"
            disabled={busy || agent.isFetching || !(read || canLogs)}
          >
            {busy && <Loader2 className="animate-spin" />}
            {t("agents.allow")}
          </Button>
        </div>
      </form>
    </AuthLayout>
  );
}
