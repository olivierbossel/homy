import {
  formatDate,
  mcpUrl,
  useApiTokens,
  useCreateApiToken,
  useRevokeApiToken,
  useSession,
} from "@homy/core";
import { KeyRound } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";

import { CopyField, Section } from "./settings-ui";

export function TokenSettings() {
  const { t, i18n } = useTranslation();
  const tokens = useApiTokens();
  const create = useCreateApiToken();
  const revoke = useRevokeApiToken();
  const [name, setName] = useState("");
  const server = useSession((s) => s.serverUrl) || window.location.origin;

  return (
    <Section title={t("settings.tokens")} hint={t("settings.tokensHint")}>
      <form
        className="flex flex-wrap items-end gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim())
            create.mutate(name, {
              onSuccess: () => setName(""),
              onError: (err) => toast.error(errorMessage(err, t)),
            });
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
      </form>
      {create.data && (
        <div className="mt-5 grid gap-2">
          <p className="text-sm font-medium text-brand">{t("settings.tokenCreated")}</p>
          <CopyField value={create.data.secret} />
        </div>
      )}
      <div className="mt-6 grid gap-2 rounded-2xl bg-accent/50 p-4">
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
