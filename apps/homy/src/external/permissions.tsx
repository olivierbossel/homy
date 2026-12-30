import { Check } from "lucide-react";
import { useTranslation } from "react-i18next";

/** What an app asks for, in plain words. */
export function Permissions({ of }: { of: readonly string[] }) {
  const { t } = useTranslation();
  if (of.length === 0)
    return <p className="text-sm text-muted-foreground">{t("external.permission.none")}</p>;
  return (
    <ul className="grid gap-2">
      {of.map((p) => (
        <li key={p} className="flex items-center gap-3">
          <Check className="size-4 shrink-0 text-muted-foreground" aria-hidden />
          {t(`external.permission.${p.replace(":", "_")}`)}
        </li>
      ))}
    </ul>
  );
}
