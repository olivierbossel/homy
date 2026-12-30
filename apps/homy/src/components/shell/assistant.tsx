import {
  ApiError,
  type AppId,
  type AssistantMessage,
  formatDate,
  useConversation,
  useConversations,
  useDeleteConversation,
  useSendAssistantMessage,
  useVoiceStatus,
  useWriteDown,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import {
  ArrowUp,
  History,
  Loader2,
  MessageSquarePlus,
  Mic,
  Sparkles,
  Square,
  Trash2,
  Wrench,
  X,
} from "lucide-react";
import { Fragment, type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useApps } from "@/apps";
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Textarea } from "@/components/ui/textarea";
import { useToolApp } from "@/external";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useAssistant } from "@/lib/palette";
import { canRecord, useRecorder } from "@/lib/recorder";
import { PendingMailList } from "./pending-mail";

const SUGGESTIONS = ["week", "shopping", "spent", "next"] as const;

/** Inline **bold** only; everything else stays plain text. */
function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*)/g).map((part, i) =>
    part.startsWith("**") && part.endsWith("**") ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: static split of one string
      <strong key={i} className="font-medium">
        {part.slice(2, -2)}
      </strong>
    ) : (
      // biome-ignore lint/suspicious/noArrayIndexKey: static split of one string
      <Fragment key={i}>{part}</Fragment>
    ),
  );
}

/** Paragraphs and "- " lists, which is all the assistant is asked to write. */
function Prose({ text }: { text: string }) {
  const blocks: ReactNode[] = [];
  let list: string[] = [];
  const flush = () => {
    if (list.length)
      blocks.push(
        <ul
          key={`l${blocks.length}`}
          className="grid list-disc gap-1 pl-5 marker:text-muted-foreground"
        >
          {list.map((li, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: list items of one message
            <li key={i}>{inline(li)}</li>
          ))}
        </ul>,
      );
    list = [];
  };
  for (const line of text.split("\n")) {
    const item = line.match(/^\s*(?:[-*•]|\d+\.)\s+(.*)$/);
    if (item) {
      list.push(item[1] ?? "");
      continue;
    }
    flush();
    if (line.trim())
      blocks.push(<p key={`p${blocks.length}`}>{inline(line.replace(/^#+\s*/, ""))}</p>);
  }
  flush();
  return <div className="grid gap-2 leading-relaxed">{blocks}</div>;
}

type ItemLink = AssistantMessage["results"][number]["links"][number];

/** The app that shows each kind of item. */
const LINK_APP: Record<string, AppId> = {
  bill: "money",
  event: "calendar",
  document: "documents",
  photo: "photos",
  contact: "contacts",
  list: "shopping",
  todo: "todo",
  todo_list: "todo",
};

/** Where an item opens when it is not on its app's main page. */
const LINK_PATH: Record<string, string> = { bill: "/money/bills" };

/** For each exchange, the items its tools found, keyed by the exchange's last answer. */
function linksByAnswer(messages: AssistantMessage[]): Map<string, ItemLink[]> {
  const out = new Map<string, ItemLink[]>();
  let turn: ItemLink[] = [];
  let last: string | null = null;
  const flush = () => {
    if (last && turn.length) {
      const seen = new Set<string>();
      out.set(
        last,
        turn.filter((l) => !seen.has(l.id) && seen.add(l.id)),
      );
    }
    turn = [];
    last = null;
  };
  for (const m of messages) {
    if (m.role === "user") flush();
    for (const r of m.results) turn.push(...r.links);
    if (m.role === "assistant") last = m.id;
  }
  flush();
  return out;
}

/** Chips that open what the assistant found or changed, in apps this member has. */
function LinkChips({ links }: { links: ItemLink[] }) {
  const { t } = useTranslation();
  const apps = useApps();
  const navigate = useNavigate();
  const close = useAssistant((s) => s.setOpen);
  const shown = links.flatMap((l) => {
    const app = apps.find((a) => a.id === LINK_APP[l.kind]);
    return app ? [{ l, app }] : [];
  });
  if (!shown.length) return null;
  return (
    <ul className="flex flex-wrap gap-1.5" aria-label={t("assistant.links")}>
      {shown.map(({ l, app }) => (
        <li key={`${l.kind}-${l.id}`}>
          <button
            type="button"
            onClick={() => {
              close(false);
              void navigate({
                to: LINK_PATH[l.kind] ?? app.path,
                search: (l.date ? { open: l.id, date: l.date } : { open: l.id }) as never,
              });
            }}
            className="inline-flex max-w-56 items-center gap-1.5 rounded-full bg-secondary py-1 pr-3 pl-1 text-xs ring-1 ring-border transition-colors hover:bg-accent"
          >
            <span className="tile size-5 shrink-0 [&_svg]:size-3" style={tileStyle(app.id)}>
              <app.icon />
            </span>
            <span className="truncate">{l.label}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

function Bubble({ m, links }: { m: AssistantMessage; links: ItemLink[] }) {
  const { t } = useTranslation();
  const toolApp = useToolApp();
  if (m.role === "tool") return null;
  if (m.role === "user")
    return (
      <div className="ml-10 self-end rounded-2xl rounded-br-md bg-brand-soft px-4 py-2.5 whitespace-pre-wrap">
        {m.text}
      </div>
    );
  return (
    <div className="mr-6 grid gap-2">
      {m.tool_calls.length > 0 && (
        <p className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
          <Wrench className="size-3" />
          {[
            ...new Set(
              m.tool_calls.map((c) => toolApp(c.name) ?? t(`assistant.tools.${c.name}`, c.name)),
            ),
          ].join(" · ")}
        </p>
      )}
      {m.text && <Prose text={m.text} />}
      <LinkChips links={links} />
    </div>
  );
}

function Thinking() {
  const { t } = useTranslation();
  return (
    <div className="flex items-center gap-2 text-sm text-muted-foreground" aria-live="polite">
      <span className="flex gap-1">
        {[0, 150, 300].map((d) => (
          <span
            key={d}
            className="size-1.5 animate-pulse rounded-full bg-brand motion-reduce:animate-none"
            style={{ animationDelay: `${d}ms` }}
          />
        ))}
      </span>
      {t("assistant.thinking")}
    </div>
  );
}

function HistoryList({ onPick }: { onPick: (id: string) => void }) {
  const { t, i18n } = useTranslation();
  const list = useConversations();
  const remove = useDeleteConversation();
  const current = useAssistant((s) => s.conversationId);
  const show = useAssistant((s) => s.show);
  if (list.data && list.data.length === 0)
    return <p className="px-6 py-8 text-sm text-muted-foreground">{t("assistant.noHistory")}</p>;
  return (
    <ul className="grid gap-1 px-3 py-2">
      {list.data?.map((c) => (
        <li key={c.id} className="group flex items-center gap-1">
          <button
            type="button"
            onClick={() => onPick(c.id)}
            className="min-w-0 flex-1 rounded-xl px-3 py-2.5 text-left transition hover:bg-accent"
          >
            <p className="truncate">{c.title}</p>
            <p className="text-xs text-muted-foreground">
              {formatDate(c.updated_at, i18n.language)}
            </p>
          </button>
          <Button
            variant="destructive-ghost"
            size="icon"
            aria-label={t("assistant.delete")}
            className="rounded-full opacity-0 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100"
            onClick={() => remove.mutate(c.id, { onSuccess: () => c.id === current && show(null) })}
          >
            <Trash2 />
          </Button>
        </li>
      ))}
    </ul>
  );
}

/** Speak instead of typing: what was said comes back as text, to check before it is sent. */
function useDictation(onText: (text: string) => void) {
  const { t, i18n } = useTranslation();
  const writeDown = useWriteDown();
  const recorder = useRecorder(
    (wav) =>
      writeDown.mutate(
        { recording: wav, lang: i18n.language.slice(0, 2) },
        {
          onSuccess: (text) => (text ? onText(text) : toast.info(t("assistant.heardNothing"))),
          onError: (e) => toast.error(errorMessage(e, t)),
        },
      ),
    (e) => {
      const name = e instanceof DOMException ? e.name : "";
      if (name === "NotAllowedError") toast.error(t("assistant.microphoneDenied"));
      else if (name === "NotFoundError") toast.error(t("assistant.microphoneMissing"));
      else toast.error(t("errors.generic"));
    },
  );
  return {
    ...recorder,
    writing: writeDown.isPending,
    toggle: () => {
      if (recorder.recording) recorder.stop();
      else if (canRecord()) void recorder.start();
      else toast.error(t("assistant.microphoneInsecure"));
    },
  };
}

const clock = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

/** The assistant: a side sheet with one conversation at a time and the history behind a toggle. */
export function AssistantSheet() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { open, setOpen, conversationId, show, take } = useAssistant();
  const question = useAssistant((s) => s.question);
  const conversation = useConversation(conversationId);
  const send = useSendAssistantMessage();
  const [text, setText] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [historyOpen, setHistoryOpen] = useState(false);
  const end = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const listening = useVoiceStatus().data?.listening ?? false;
  const dictation = useDictation((said) => {
    setText((before) => (before.trim() ? `${before.trimEnd()} ${said}` : said));
    input.current?.focus();
  });
  const { cancel: dropRecording } = dictation;
  // The microphone goes off with the sheet.
  useEffect(() => {
    if (!open) dropRecording();
  }, [open, dropRecording]);

  const submit = (value: string) => {
    const q = value.trim();
    if (!q || send.isPending) return;
    setPending(q);
    setText("");
    setHistoryOpen(false);
    send.mutate(
      { conversationId, text: q },
      {
        onSuccess: (r) => {
          if (r.conversation_id !== conversationId) show(r.conversation_id);
        },
        onSettled: () => setPending(null),
      },
    );
  };

  // A question asked from the palette is sent as soon as the sheet opens, in a new conversation.
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs once per question
  useEffect(() => {
    if (open && question) {
      const q = take();
      if (q) {
        show(null);
        send.reset();
        setTimeout(() => submit(q), 0);
      }
    }
  }, [open, question]);

  const messages = conversationId ? (conversation.data?.messages ?? []) : [];
  const count = messages.length;
  const links = linksByAnswer(messages);
  // biome-ignore lint/correctness/useExhaustiveDependencies: scroll when messages change
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end", behavior: "smooth" });
  }, [count, pending]);

  const notConfigured = send.error instanceof ApiError && send.error.status === 409;
  const empty = !historyOpen && messages.length === 0 && !pending;

  return (
    <Sheet open={open} onOpenChange={setOpen}>
      <SheetContent
        size="lg"
        className="gap-0"
        onOpenAutoFocus={(e) => {
          e.preventDefault();
          input.current?.focus();
        }}
      >
        <SheetHeader className="flex-row items-center gap-2 border-b border-border px-4 py-3 pr-12">
          <Sparkles className="size-4 text-brand" />
          <SheetTitle className="flex-1 text-base font-medium">{t("assistant.title")}</SheetTitle>
          <SheetDescription className="sr-only">{t("assistant.helloHint")}</SheetDescription>
          <Button
            variant={historyOpen ? "secondary" : "ghost"}
            size="icon"
            className="rounded-full"
            aria-label={t("assistant.history")}
            aria-pressed={historyOpen}
            onClick={() => setHistoryOpen((h) => !h)}
          >
            <History />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            className="rounded-full"
            aria-label={t("assistant.newChat")}
            onClick={() => {
              show(null);
              send.reset();
              setHistoryOpen(false);
              input.current?.focus();
            }}
          >
            <MessageSquarePlus />
          </Button>
        </SheetHeader>

        <div className="min-h-0 flex-1 overflow-y-auto">
          {historyOpen ? (
            <>
              <p className="px-6 pt-4 text-xs font-medium tracking-wide text-muted-foreground uppercase">
                {t("assistant.history")}
              </p>
              <HistoryList
                onPick={(id) => {
                  show(id);
                  send.reset();
                  setHistoryOpen(false);
                }}
              />
            </>
          ) : empty ? (
            <div className="grid gap-6 px-6 py-10">
              <div className="grid gap-2">
                <p className="text-2xl font-light tracking-tight">{t("assistant.hello")}</p>
                <p className="text-sm text-muted-foreground">{t("assistant.helloHint")}</p>
              </div>
              <div className="flex flex-wrap gap-2">
                {SUGGESTIONS.map((k) => (
                  <button
                    key={k}
                    type="button"
                    onClick={() => submit(t(`assistant.suggestions.${k}`))}
                    className="rounded-full bg-accent px-3.5 py-2 text-left text-sm transition hover:bg-accent/70"
                  >
                    {t(`assistant.suggestions.${k}`)}
                  </button>
                ))}
              </div>
            </div>
          ) : (
            <div className="flex flex-col gap-5 px-5 py-6" aria-live="polite">
              {messages.map((m) => (
                <Bubble key={m.id} m={m} links={links.get(m.id) ?? []} />
              ))}
              {pending && (
                <>
                  <div className="ml-10 self-end rounded-2xl rounded-br-md bg-brand-soft px-4 py-2.5 whitespace-pre-wrap">
                    {pending}
                  </div>
                  <Thinking />
                </>
              )}
              <div ref={end} />
            </div>
          )}
          {!historyOpen && open && <PendingMailList />}
          {send.isError && !historyOpen && (
            <div className="mx-5 mb-4 grid gap-3 rounded-2xl bg-accent/60 p-4 text-sm">
              <p>{notConfigured ? t("assistant.notConfigured") : t("assistant.failed")}</p>
              {notConfigured && (
                <Button
                  size="sm"
                  className="w-fit rounded-full"
                  onClick={() => {
                    setOpen(false);
                    void navigate({
                      to: "/household/$section",
                      params: { section: "ai" },
                    });
                  }}
                >
                  {t("assistant.openSettings")}
                </Button>
              )}
            </div>
          )}
        </div>

        <form
          className="flex items-end gap-2 border-t border-border p-3"
          onSubmit={(e) => {
            e.preventDefault();
            submit(text);
          }}
        >
          <Textarea
            ref={input}
            value={text}
            rows={1}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                submit(text);
              }
            }}
            placeholder={t("assistant.placeholder")}
            aria-label={t("assistant.placeholder")}
            className={`max-h-40 min-h-11 resize-none rounded-2xl px-4 py-3 ${dictation.recording ? "hidden" : ""}`}
          />
          {dictation.recording && (
            <div className="flex h-11 min-w-0 flex-1 items-center gap-2 rounded-2xl bg-brand-soft pr-1 pl-4 text-sm">
              <span
                aria-hidden
                className="size-2 shrink-0 animate-pulse rounded-full bg-brand motion-reduce:animate-none"
              />
              <span className="flex-1 truncate tabular-nums" role="timer">
                {t("assistant.recording", { time: clock(dictation.seconds) })}
              </span>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="rounded-full"
                aria-label={t("assistant.cancelRecording")}
                onClick={() => {
                  dictation.cancel();
                  setTimeout(() => input.current?.focus(), 0);
                }}
              >
                <X />
              </Button>
            </div>
          )}
          {listening && (
            <Button
              type="button"
              size="icon"
              variant={dictation.recording ? "default" : "ghost"}
              className="size-11 shrink-0 rounded-full"
              aria-label={t(
                dictation.writing
                  ? "assistant.writingDown"
                  : dictation.recording
                    ? "assistant.stopRecording"
                    : "assistant.speak",
              )}
              aria-busy={dictation.writing}
              disabled={send.isPending || dictation.writing}
              onClick={dictation.toggle}
            >
              {dictation.writing ? (
                <Loader2 className="animate-spin" />
              ) : dictation.recording ? (
                <Square className="fill-current" />
              ) : (
                <Mic />
              )}
            </Button>
          )}
          <Button
            type="submit"
            size="icon"
            className="size-11 shrink-0 rounded-full"
            aria-label={t("assistant.send")}
            disabled={!text.trim() || send.isPending || dictation.recording}
          >
            <ArrowUp />
          </Button>
        </form>
      </SheetContent>
    </Sheet>
  );
}
