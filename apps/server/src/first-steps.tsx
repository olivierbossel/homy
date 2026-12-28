import { type Language, languages } from "@homy/core";
import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AuthLayout } from "@/components/auth-layout";
import { Toggle } from "@/components/settings-fields";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { LANGUAGE_LABELS, saveLanguage } from "@/lib/language";
import { attempt } from "./app";
import { FolderField, ListenField, PortField, useFolder, usePort } from "./fields";
import { native, type Setup } from "./native";

/** Language, folder, network, two choices: each with a value that works, so Continue is enough. */
export function FirstSteps({ setup, onDone }: { setup: Setup; onDone: () => Promise<void> }) {
  const { t, i18n } = useTranslation();
  const [step, setStep] = useState(0);
  const [dataDir, setDataDir] = useState(setup.default_data_dir);
  const folder = useFolder(dataDir);
  const port = usePort(8787);
  const [listen, setListen] = useState("network");
  const [login, setLogin] = useState(true);
  const [tunnel, setTunnel] = useState(false);
  const [pending, setPending] = useState(false);

  // The first port that is offered works, without a question.
  const suggested = useRef(false);
  const { answer, setText } = port;
  useEffect(() => {
    if (!answer || suggested.current) return;
    suggested.current = true;
    if (!answer.free && answer.next) setText(String(answer.next));
  }, [answer, setText]);

  const finish = async () => {
    if (port.value === null) return;
    const options = {
      data_dir: dataDir,
      port: port.value,
      listen,
      name: "",
      discovery: true,
      tunnel,
    };
    setPending(true);
    if (await attempt(t, () => native.save(options))) {
      // The server runs: a system that refuses this one is no reason to stop here.
      await attempt(t, () => native.setOpensAtLogin(login));
      await onDone();
    }
    setPending(false);
  };

  const steps: { title: string; hint: string; body: ReactNode; ready: boolean }[] = [
    {
      title: t("serverApp.welcomeTitle"),
      hint: t("serverApp.welcomeHint"),
      ready: true,
      body: (
        <ToggleGroup
          type="single"
          variant="outline"
          aria-label={t("settings.language")}
          value={i18n.language}
          onValueChange={(v) => {
            if (!v) return;
            void i18n.changeLanguage(v);
            saveLanguage(v as Language);
          }}
        >
          {languages.map((l) => (
            <ToggleGroupItem key={l} value={l} lang={l} className="h-(--control) px-5">
              {LANGUAGE_LABELS[l]}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      ),
    },
    {
      title: t("serverApp.folderTitle"),
      hint: t("serverApp.folderHint"),
      ready: folder.ok,
      body: <FolderField path={dataDir} folder={folder.folder} onChange={setDataDir} />,
    },
    {
      title: t("serverApp.networkTitle"),
      hint: "",
      ready: port.value !== null,
      body: (
        <>
          <ListenField value={listen} onChange={setListen} />
          <PortField field={port} />
        </>
      ),
    },
    {
      title: t("serverApp.lastTitle"),
      hint: t("serverApp.networkHint"),
      ready: port.value !== null && folder.ok,
      body: (
        <>
          <Toggle
            label={t("serverApp.login")}
            hint={t("serverApp.loginHint")}
            checked={login}
            disabled={pending}
            onChange={setLogin}
          />
          <Toggle
            label={t("serverApp.tunnel")}
            hint={t("serverApp.tunnelHint")}
            checked={tunnel}
            disabled={pending}
            onChange={setTunnel}
          />
        </>
      ),
    },
  ];
  const shown = steps[step];
  if (!shown) return null;
  const { title, hint, body, ready } = shown;
  const last = step === steps.length - 1;
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!ready || pending) return;
    if (last) void finish();
    else setStep(step + 1);
  };

  return (
    <AuthLayout title={title} hint={hint}>
      <form key={step} onSubmit={submit} className="grid animate-in gap-6 duration-200 fade-in-0">
        {body}
        <div className="flex flex-wrap justify-between gap-3">
          <Button type="submit" disabled={!ready || pending} className="order-2 ml-auto">
            {t(`serverApp.${step === 0 ? "begin" : last ? "finish" : "next"}`)}
          </Button>
          {step > 0 && (
            <Button
              type="button"
              variant="ghost"
              disabled={pending}
              onClick={() => setStep(step - 1)}
            >
              {t("serverApp.back")}
            </Button>
          )}
        </div>
      </form>
    </AuthLayout>
  );
}
