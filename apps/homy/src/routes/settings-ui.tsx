import { Check, Copy } from "lucide-react";
import { createContext, type ReactNode, useContext, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

/** True in the settings drawer, which is the surface: its sections draw no panel of their own. */
export const InDrawer = createContext(false);

export function Section({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children: ReactNode;
}) {
  const inDrawer = useContext(InDrawer);
  return (
    <section className={inDrawer ? undefined : "panel max-w-3xl p-(--panel-pad)"}>
      <h2 className={cn("text-lg font-medium", inDrawer && "pr-8")}>{title}</h2>
      {hint && <p className="mt-1 text-sm text-muted-foreground">{hint}</p>}
      <div className="mt-6">{children}</div>
    </section>
  );
}

export function CopyField({ value }: { value: string }) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);
  return (
    <div className="flex items-center gap-2 rounded-xl bg-secondary p-1.5 pl-4 ring-1 ring-border">
      <code className="min-w-0 flex-1 truncate font-mono text-sm">{value}</code>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        className="rounded-full"
        onClick={async () => {
          await navigator.clipboard.writeText(value);
          setCopied(true);
          setTimeout(() => setCopied(false), 1500);
        }}
      >
        {copied ? <Check /> : <Copy />} {copied ? t("settings.copied") : t("settings.copy")}
      </Button>
    </div>
  );
}

/** Says that only the owner and admins change a household setting. */
export function ReadOnlyNote({ className }: { className?: string }) {
  const { t } = useTranslation();
  return (
    <p className={cn("rounded-2xl bg-secondary px-4 py-3 text-sm", className)}>
      {t("settings.readOnly")}
    </p>
  );
}
