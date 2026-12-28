import {
  Bold,
  Code,
  Heading,
  Italic,
  Link,
  List,
  ListChecks,
  type LucideIcon,
  Quote,
} from "lucide-react";
import type { RefObject } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import type { CodeHandle } from "./code";

/** The buttons that write Markdown for the member. */
export function MarkdownTools({ code }: { code: RefObject<CodeHandle | null> }) {
  const { t } = useTranslation();
  const text = t("editor.linkText");
  const tools: [string, LucideIcon, (c: CodeHandle) => void][] = [
    [t("editor.heading"), Heading, (c) => c.prefix("## ")],
    [t("editor.bold"), Bold, (c) => c.wrap("**", "**", text)],
    [t("editor.italic"), Italic, (c) => c.wrap("_", "_", text)],
    [t("editor.list"), List, (c) => c.prefix("- ")],
    [t("editor.tasks"), ListChecks, (c) => c.prefix("- [ ] ")],
    [t("editor.quote"), Quote, (c) => c.prefix("> ")],
    [t("editor.link"), Link, (c) => c.wrap("[", "](https://)", text)],
    [t("editor.code"), Code, (c) => c.wrap("`", "`", text)],
  ];
  return (
    <div
      role="toolbar"
      aria-label={t("editor.format")}
      className="flex gap-1 overflow-x-auto border-b border-border px-3 py-1.5"
    >
      {tools.map(([label, Icon, run]) => (
        <Button
          key={label}
          variant="ghost"
          size="icon"
          className="shrink-0"
          aria-label={label}
          title={label}
          onClick={() => code.current && run(code.current)}
        >
          <Icon />
        </Button>
      ))}
    </div>
  );
}
