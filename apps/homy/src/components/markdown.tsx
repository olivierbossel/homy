import { Square, SquareCheck } from "lucide-react";
import { memo } from "react";
import { useTranslation } from "react-i18next";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { cn } from "@/lib/utils";
import { openLink } from "@/platform/open-link";

/**
 * Markdown as a page. HTML in it stays text, and pictures from the internet are not loaded: a file
 * someone sent must not tell them it was read.
 */
const Markdown = memo(function Markdown({ text, className }: { text: string; className?: string }) {
  const { t } = useTranslation();
  return (
    <div className={cn("markdown", className)}>
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ href, children }) =>
            href && /^(https?:|mailto:|tel:)/i.test(href) ? (
              <a
                href={href}
                target="_blank"
                rel="noopener noreferrer"
                onClick={(e) => {
                  e.preventDefault();
                  void openLink(href);
                }}
              >
                {children}
              </a>
            ) : (
              <span>{children}</span>
            ),
          // To-dos are ticked in the text, not here.
          input: ({ checked }) => {
            const Box = checked ? SquareCheck : Square;
            return (
              <Box
                role="img"
                aria-label={t(checked ? "editor.done" : "editor.toDo")}
                className="mr-1.5 inline size-[1.1em] align-[-0.15em] text-muted-foreground"
              />
            );
          },
          img: ({ alt }) => <em>{alt}</em>,
          table: ({ children }) => (
            <div className="overflow-x-auto">
              <table>{children}</table>
            </div>
          ),
        }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
});

export default Markdown;
