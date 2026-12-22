import { useTranslation } from "react-i18next";
import { modules, tileStyle } from "@/lib/modules";

export function ModulePlaceholder({ id }: { id: string }) {
  const { t } = useTranslation();
  const mod = modules.find((m) => m.id === id);
  const Icon = mod?.icon;
  return (
    <div className="grid gap-4">
      <h1 className="px-2 pt-4 pb-2 text-4xl font-light tracking-tight lg:pt-10">
        {t(`nav.${id}`)}
      </h1>
      <section className="panel flex flex-col items-center gap-4 px-6 py-16 text-center">
        {Icon && (
          <span className="tile size-14" style={tileStyle(id)}>
            <Icon className="size-6" strokeWidth={1.5} />
          </span>
        )}
        <p className="max-w-sm text-muted-foreground">{t("today.soon")}</p>
      </section>
    </div>
  );
}
