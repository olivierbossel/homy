import { formatBytes } from "@homy/core";
import { FolderOpen } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { FieldError } from "@/components/auth-layout";
import { Choice } from "@/components/settings-fields";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { type Folder, native } from "./native";

// The options that are checked before they are used, in the first steps and in Options.

/** What a folder is, asked again for each one. `ok`: Homy can keep its data there. */
export function useFolder(path: string) {
  const [found, setFound] = useState<{ path: string; folder: Folder } | null>(null);
  useEffect(() => {
    let current = true;
    void native.inspectFolder(path).then((folder) => current && setFound({ path, folder }));
    return () => {
      current = false;
    };
  }, [path]);
  const folder = found?.path === path ? found.folder : null;
  return { folder, ok: !!folder?.writable && !folder.occupied };
}

export function FolderField({
  path,
  folder,
  onChange,
}: {
  path: string;
  folder: Folder | null;
  onChange: (path: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const problem =
    folder &&
    (!folder.writable
      ? t("serverApp.folderReadOnly")
      : folder.occupied
        ? t("serverApp.folderOccupied")
        : undefined);
  return (
    <div className="grid gap-2">
      <p id={id} className="text-sm font-medium">
        {t("serverApp.folder")}
      </p>
      <p className="rounded-xl bg-muted px-4 py-3 text-sm break-all" data-testid="folder">
        {path}
      </p>
      <Button
        type="button"
        variant="outline"
        className="justify-self-start"
        aria-describedby={id}
        onClick={async () => {
          const picked = await native.pickFolder(path);
          if (picked) onChange(picked);
        }}
      >
        <FolderOpen />
        {t("serverApp.chooseFolder")}
      </Button>
      <div aria-live="polite" className="grid min-h-6 gap-1 text-sm text-muted-foreground">
        {folder?.homy && <p className="text-foreground">{t("serverApp.folderHomy")}</p>}
        {folder && !problem && folder.free_bytes !== null && (
          <p>
            {t("serverApp.folderFree", { size: formatBytes(folder.free_bytes, i18n.language) })}
          </p>
        )}
      </div>
      <FieldError message={problem || undefined} />
    </div>
  );
}

/** The port as typed, checked once the person stops typing. `value` is null until it is usable. */
export function usePort(initial: number) {
  const [text, setText] = useState(String(initial));
  const port = /^\d{1,5}$/.test(text.trim()) ? Number(text) : 0;
  const valid = port >= 1 && port <= 65535;
  const [checked, setChecked] = useState<{ port: number; free: boolean; next: number | null }>();
  useEffect(() => {
    if (!valid) return;
    let current = true;
    const timer = setTimeout(async () => {
      const answer = await native.checkPort(port);
      if (current) setChecked({ port, ...answer });
    }, 250);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [port, valid]);
  const answer = checked?.port === port ? checked : undefined;
  return { text, setText, valid, answer, value: valid && answer?.free ? port : null, port };
}

export function PortField({ field }: { field: ReturnType<typeof usePort> }) {
  const { t } = useTranslation();
  const id = useId();
  const taken = field.valid && field.answer && !field.answer.free;
  const next = taken ? field.answer?.next : null;
  return (
    <div className="grid gap-2">
      <div>
        <label htmlFor={id} className="text-sm font-medium">
          {t("serverApp.port")}
        </label>
        <p className="text-sm text-muted-foreground">{t("serverApp.portHint")}</p>
      </div>
      <Input
        id={id}
        inputMode="numeric"
        autoComplete="off"
        className="w-32 tabular-nums"
        value={field.text}
        aria-invalid={!field.valid || taken}
        onChange={(e) => field.setText(e.target.value)}
      />
      {!field.valid && <FieldError message={t("serverApp.portInvalid")} />}
      {taken && (
        <div className="flex flex-wrap items-center gap-3">
          <FieldError message={t("serverApp.portTaken", { port: field.port })} />
          {next && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => field.setText(String(next))}
            >
              {t("serverApp.portUse", { port: next })}
            </Button>
          )}
        </div>
      )}
    </div>
  );
}

export function ListenField({
  value,
  onChange,
}: {
  value: string;
  onChange: (listen: string) => void;
}) {
  const { t } = useTranslation();
  const options: [string, string][] = [
    ["network", t("serverApp.listenNetwork")],
    ["computer", t("serverApp.listenComputer")],
  ];
  // Written in the file by hand: kept as it is.
  if (!options.some(([v]) => v === value))
    options.push([value, t("serverApp.listenOther", { address: value })]);
  return (
    <Choice
      label={t("serverApp.listen")}
      hint={t("serverApp.networkHint")}
      value={value}
      options={options}
      disabled={false}
      onChange={onChange}
    />
  );
}
