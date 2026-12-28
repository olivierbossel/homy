import {
  formatDate,
  mcpUrl,
  useAgents,
  useApiTokens,
  useCreateApiToken,
  useCurrentHousehold,
  useDisconnectAgent,
  useMe,
  useRevokeApiToken,
  useSession,
} from "@homy/core";
import { KeyRound, Unplug } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";

import { CopyField, Section } from "./settings-ui";

export function TokenSettings() {
  return (
    <>
      <ConnectedAgents />
      <ApiTokens />
    </>
  );
}

/** Agents such as Claude or ChatGPT that signed in as me. */
function ConnectedAgents() {
  const { t, i18n } = useTranslation();
  const agents = useAgents();
  const disconnect = useDisconnectAgent();
  const server = useSession((s) => s.serverUrl) || window.location.origin;
  const address = mcpUrl(server);
  return (
    <Section title={t("agents.connected")} hint={t("agents.neverMore")}>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-2 rounded-2xl bg-accent/50 p-4">
        <p className="text-sm font-medium">{t("agents.address")}</p>
        <CopyField value={address} />
        {!address.startsWith("https://") && (
          <p className="text-sm text-muted-foreground text-pretty">{t("agents.needsPublic")}</p>
        )}
      </div>
      {agents.data?.length === 0 && (
        <p className="mt-6 text-sm text-muted-foreground">{t("agents.none")}</p>
      )}
      <ul className="mt-6 divide-y divide-border" aria-label={t("agents.connected")}>
        {agents.data?.map((a) => {
          const end = () =>
            disconnect.mutate(a.id, { onError: (err) => toast.error(errorMessage(err, t)) });
          const actions: ItemActions = [
            { label: t("agents.disconnect"), icon: Unplug, destructive: true, onSelect: end },
          ];
          const may = [
            a.can_read && t("agents.read"),
            a.can_write && t("agents.write"),
            a.can_logs && t("agents.logs"),
          ].filter(Boolean);
          return (
            <ItemMenu key={a.id} actions={actions}>
              <li className="flex items-center gap-3 py-3">
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium">{a.name}</p>
                  <p className="text-sm text-muted-foreground">{may.join(" · ")}</p>
                  <p className="text-sm text-muted-foreground">
                    {a.last_used_at
                      ? t("settings.lastUsed", { date: formatDate(a.last_used_at, i18n.language) })
                      : t("settings.neverUsed")}
                  </p>
                </div>
                <Button
                  variant="outline"
                  className="rounded-full text-destructive hover:text-destructive"
                  aria-label={`${t("agents.disconnect")} ${a.name}`}
                  onClick={end}
                >
                  {t("agents.disconnect")}
                </Button>
              </li>
            </ItemMenu>
          );
        })}
      </ul>
    </Section>
  );
}

function ApiTokens() {
  const { t, i18n } = useTranslation();
  const tokens = useApiTokens();
  const create = useCreateApiToken();
  const revoke = useRevokeApiToken();
  const [name, setName] = useState("");
  const [logs, setLogs] = useState(false);
  const isAdmin = useMe().data?.is_admin;
  const mayLogs = useCurrentHousehold()?.role === "owner" || !!isAdmin;
  const server = useSession((s) => s.serverUrl) || window.location.origin;

  return (
    <Section title={t("settings.tokens")} hint={t("settings.tokensHint")}>
      <form
        className="flex flex-wrap items-end gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim())
            create.mutate(
              { name, can_logs: logs && mayLogs },
              {
                onSuccess: () => {
                  setName("");
                  setLogs(false);
                },
                onError: (err) => toast.error(errorMessage(err, t)),
              },
            );
        }}
      >
        <div className="grid flex-1 gap-2">
          <Label htmlFor="tname">{t("settings.tokenName")}</Label>
          <Input
            id="tname"
            placeholder="OpenClaw · Telegram"
            value={name}
            onChange={(e) => setName(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <Button type="submit" className="h-11 rounded-full px-5" disabled={create.isPending}>
          <KeyRound /> {t("settings.createToken")}
        </Button>
        {mayLogs && (
          <Label
            variant="choice"
            htmlFor="tlogs"
            className="flex min-h-11 basis-full items-center gap-3"
          >
            <Switch id="tlogs" checked={logs} onCheckedChange={setLogs} />
            {t("agents.tokenLogs")}
          </Label>
        )}
      </form>
      {create.data && (
        <div className="mt-5 grid grid-cols-[minmax(0,1fr)] gap-2">
          <p className="text-sm font-medium text-brand">{t("settings.tokenCreated")}</p>
          <CopyField value={create.data.secret} />
        </div>
      )}
      <div className="mt-6 grid grid-cols-[minmax(0,1fr)] gap-2 rounded-2xl bg-accent/50 p-4">
        <p className="text-sm font-medium">{t("settings.mcp")}</p>
        <CopyField value={mcpUrl(server)} />
        <p className="text-sm text-muted-foreground">{t("settings.mcpHint")}</p>
      </div>
      <ul className="mt-6 divide-y divide-border">
        {tokens.data?.map((tok) => (
          <li key={tok.id} className="flex items-center gap-3 py-3">
            <div className="min-w-0 flex-1">
              <p className="truncate font-medium">{tok.name}</p>
              <p className="text-sm text-muted-foreground">
                <code className="font-mono">{tok.prefix}…</code> ·{" "}
                {tok.can_logs && `${t("agents.tokenLogs")} · `}
                {tok.last_used_at
                  ? t("settings.lastUsed", { date: formatDate(tok.last_used_at, i18n.language) })
                  : t("settings.neverUsed")}
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              className="ml-6 rounded-full text-destructive hover:text-destructive"
              onClick={() => revoke.mutate(tok.id)}
            >
              {t("settings.revoke")}
            </Button>
          </li>
        ))}
      </ul>
    </Section>
  );
}
