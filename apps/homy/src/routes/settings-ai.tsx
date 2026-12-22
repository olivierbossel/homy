import {
  type AiProviderKind,
  useAiSettings,
  useMe,
  useTestAi,
  useUpdateAiSettings,
} from "@homy/core";
import { Loader2, PlugZap } from "lucide-react";
import { useEffect, useId, useState } from "react";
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
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings";

type ProviderChoice = AiProviderKind | "default";

export function AiSettingsPanel() {
  const { t } = useTranslation();
  const ids = useId();
  const me = useMe().data;
  const settings = useAiSettings();
  const update = useUpdateAiSettings();
  const test = useTestAi();
  const canEdit = me?.role !== "member";

  const [provider, setProvider] = useState<ProviderChoice>("default");
  const [model, setModel] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [ollamaUrl, setOllamaUrl] = useState("");
  const [embedModel, setEmbedModel] = useState("");

  const data = settings.data;
  useEffect(() => {
    if (!data) return;
    setProvider(data.provider ?? "default");
    setModel(data.model ?? "");
    setOllamaUrl(data.ollama_url ?? "");
    setEmbedModel(data.embed_model ?? "");
    setApiKey("");
  }, [data]);

  if (!data) {
    return (
      <Section title={t("settings.ai")}>
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      </Section>
    );
  }

  const effective = provider === "default" ? data.effective.provider : provider;
  const providerLabel = (p: AiProviderKind) =>
    t(
      p === "claude"
        ? "settings.aiClaude"
        : p === "ollama"
          ? "settings.aiOllama"
          : "settings.aiOff",
    );

  const save = (body: Parameters<typeof update.mutate>[0]) =>
    update.mutate(body, {
      onSuccess: () => toast.success(t("settings.saved")),
      onError: (err) => toast.error(errorMessage(err, t)),
    });

  const keyHint = data.has_api_key
    ? t("settings.aiKeyStored")
    : data.server_has_api_key
      ? t("settings.aiKeyServer")
      : t("settings.aiKeyMissing");

  return (
    <Section title={t("settings.ai")} hint={t("settings.aiHint")}>
      <div className="mb-6 flex flex-wrap items-center gap-3">
        <Badge variant={data.effective.ready ? "secondary" : "outline"} className="rounded-full">
          <span
            aria-hidden
            className={`size-1.5 rounded-full ${data.effective.ready ? "bg-success" : "bg-muted-foreground"}`}
          />
          {data.effective.ready ? t("settings.aiReady") : t("settings.aiNotReady")}
        </Badge>
        <span className="text-sm text-muted-foreground">
          {providerLabel(data.effective.provider)}
          {data.effective.provider !== "off" && ` · ${data.effective.model}`}
        </span>
      </div>

      <form
        className="grid gap-5"
        onSubmit={(e) => {
          e.preventDefault();
          save({
            provider: provider === "default" ? null : provider,
            model: model || null,
            ollama_url: ollamaUrl || null,
            embed_model: embedModel || null,
            ...(apiKey ? { api_key: apiKey } : {}),
          });
        }}
      >
        <fieldset disabled={!canEdit} className="grid gap-5 sm:grid-cols-2">
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-provider`}>{t("settings.aiProvider")}</Label>
            <Select value={provider} onValueChange={(v) => setProvider(v as ProviderChoice)}>
              <SelectTrigger id={`${ids}-provider`} className="h-11 w-full rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="default">
                  {t("settings.aiServerDefault", { value: providerLabel(data.effective.provider) })}
                </SelectItem>
                <SelectItem value="claude">{t("settings.aiClaude")}</SelectItem>
                <SelectItem value="ollama">{t("settings.aiOllama")}</SelectItem>
                <SelectItem value="off">{t("settings.aiOff")}</SelectItem>
              </SelectContent>
            </Select>
          </div>

          {effective !== "off" && (
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-model`}>{t("settings.aiModel")}</Label>
              <Input
                id={`${ids}-model`}
                value={model}
                placeholder={data.effective.model}
                onChange={(e) => setModel(e.target.value)}
                className="h-11 rounded-xl"
              />
            </div>
          )}

          {effective === "claude" && (
            <div className="grid gap-2 sm:col-span-2">
              <Label htmlFor={`${ids}-key`}>{t("settings.aiApiKey")}</Label>
              <div className="flex gap-2">
                <Input
                  id={`${ids}-key`}
                  type="password"
                  autoComplete="off"
                  value={apiKey}
                  placeholder={data.has_api_key ? "••••••••••••" : "sk-ant-…"}
                  onChange={(e) => setApiKey(e.target.value)}
                  className="h-11 rounded-xl"
                />
                {data.has_api_key && (
                  <Button
                    type="button"
                    variant="ghost"
                    className="h-11 rounded-full"
                    onClick={() => save({ ...currentBody(data), api_key: "" })}
                  >
                    {t("settings.aiClearKey")}
                  </Button>
                )}
              </div>
              <p className="text-sm text-muted-foreground">{keyHint}</p>
            </div>
          )}

          {effective === "ollama" && (
            <>
              <div className="grid gap-2">
                <Label htmlFor={`${ids}-url`}>{t("settings.aiOllamaUrl")}</Label>
                <Input
                  id={`${ids}-url`}
                  value={ollamaUrl}
                  placeholder={data.effective.ollama_url}
                  onChange={(e) => setOllamaUrl(e.target.value)}
                  className="h-11 rounded-xl"
                />
              </div>
              <div className="grid gap-2">
                <Label htmlFor={`${ids}-embed`}>{t("settings.aiEmbedModel")}</Label>
                <Input
                  id={`${ids}-embed`}
                  value={embedModel}
                  placeholder={data.effective.embed_model}
                  onChange={(e) => setEmbedModel(e.target.value)}
                  className="h-11 rounded-xl"
                />
              </div>
            </>
          )}
        </fieldset>

        {canEdit ? (
          <div className="flex flex-wrap gap-2">
            <Button type="submit" className="h-11 rounded-full px-6" disabled={update.isPending}>
              {update.isPending && <Loader2 className="animate-spin" />}
              {t("settings.save")}
            </Button>
            <Button
              type="button"
              variant="outline"
              className="h-11 rounded-full px-5"
              disabled={test.isPending || !data.effective.ready}
              onClick={() =>
                test.mutate(undefined, {
                  onSuccess: (r) =>
                    r.ok
                      ? toast.success(t("settings.aiTestOk", { model: r.model, ms: r.latency_ms }))
                      : toast.error(t("settings.aiTestFailed", { error: r.error ?? "" })),
                  onError: (err) => toast.error(errorMessage(err, t)),
                })
              }
            >
              {test.isPending ? <Loader2 className="animate-spin" /> : <PlugZap />}
              {t("settings.aiTest")}
            </Button>
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">{t("settings.aiAdminOnly")}</p>
        )}
      </form>
    </Section>
  );
}

/** The stored settings as an update body (keeps everything, key untouched). */
function currentBody(d: NonNullable<ReturnType<typeof useAiSettings>["data"]>) {
  return {
    provider: d.provider ?? null,
    model: d.model ?? null,
    ollama_url: d.ollama_url ?? null,
    embed_model: d.embed_model ?? null,
  };
}
