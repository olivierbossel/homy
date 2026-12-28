import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";

const POLICY =
  "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; media-src data:";

/** The page with a policy that lets nothing in or out, after its doctype so it keeps its layout. */
export function seal(html: string): string {
  const doctype = /^\s*<!doctype[^>]*>/i.exec(html)?.[0] ?? "";
  return `${doctype}<meta http-equiv="Content-Security-Policy" content="${POLICY}">${html.slice(doctype.length)}`;
}

/**
 * What an HTML file looks like. It can't run scripts, load anything from the internet, or reach
 * Homy: the frame has no rights at all.
 */
export function SealedPage({
  html,
  name,
  className,
}: {
  html: string;
  name: string;
  className?: string;
}) {
  const { t } = useTranslation();
  return (
    <iframe
      sandbox=""
      srcDoc={seal(html)}
      title={t("editor.pageTitle", { name })}
      className={cn("w-full bg-white", className)}
    />
  );
}
