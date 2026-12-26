import { useApi } from "@homy/core";
import { useMutation } from "@tanstack/react-query";
import { cn } from "cn";
import { Copy, FileText, MessageCircle, Paperclip, RotateCcw, Send, X } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { Input } from "@/components/ui/input";
import {
  type Channel,
  type ChatMessage,
  type DevState,
  devPost,
  FAKES_URL,
  readFile,
  type SentFile,
  useRefresh,
} from "./api";
import { type Mark, pieces, plain } from "./markup";
import { DevicePanel, Notice } from "./panel";
import type { Simulation } from "./simulation";

export const CHANNELS: Record<Channel, { name: string; icon: typeof Send }> = {
  whatsapp: { name: "WhatsApp", icon: MessageCircle },
  telegram: { name: "Telegram", icon: Send },
};

const STYLE: Record<Mark, string> = {
  bold: "font-semibold",
  italic: "italic",
  strike: "line-through",
  code: "font-mono text-[0.8rem]",
};

function FileView({ file }: { file: SentFile }) {
  const [gone, setGone] = useState(false);
  if (file.type.startsWith("image/") && !gone)
    return (
      <img
        src={`${FAKES_URL}/dev/files/${file.id}`}
        alt={file.name}
        onError={() => setGone(true)}
        className="mb-1 max-h-48 rounded-lg"
      />
    );
  return (
    <span className="mb-1 flex items-center gap-2">
      <FileText className="size-4 shrink-0" />
      <span className="truncate">{file.name}</span>
    </span>
  );
}

function Bubble({ message, onResend }: { message: ChatMessage; onResend: (text: string) => void }) {
  const mine = message.from === "member";
  return (
    <li className={cn("flex", mine && "justify-end")}>
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div
            // biome-ignore lint/a11y/noNoninteractiveTabindex: its context menu opens from the keyboard
            tabIndex={0}
            className={cn(
              "max-w-[85%] rounded-2xl px-3 py-2 break-words whitespace-pre-wrap",
              mine ? "bg-primary text-primary-foreground" : "bg-accent",
            )}
          >
            {message.files?.map((f) => (
              <FileView key={f.id} file={f} />
            ))}
            {pieces(message).map((p, i) => {
              const className = p.marks.map((m) => STYLE[m]).join(" ");
              return p.href ? (
                // biome-ignore lint/suspicious/noArrayIndexKey: a message never changes
                <a key={i} href={p.href} target="_blank" rel="noreferrer" className="underline">
                  {p.text}
                </a>
              ) : (
                // biome-ignore lint/suspicious/noArrayIndexKey: a message never changes
                <span key={i} className={className}>
                  {p.text}
                </span>
              );
            })}
            <time className="mt-1 block text-right text-[0.65rem] opacity-60">
              {new Date(message.at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
            </time>
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent>
          <ContextMenuItem onSelect={() => void navigator.clipboard.writeText(plain(message))}>
            <Copy /> Copy
          </ContextMenuItem>
          {mine && message.text && (
            <ContextMenuItem onSelect={() => onResend(message.text)}>
              <RotateCcw /> Send again
            </ContextMenuItem>
          )}
        </ContextMenuContent>
      </ContextMenu>
    </li>
  );
}

/** What stands between the member and this chat, with the one click that settles it. */
function Setup({
  who,
  channel,
  state,
  owner,
}: {
  who: Simulation;
  channel: Channel;
  state: DevState;
  owner: boolean;
}) {
  const api = useApi();
  const refresh = useRefresh();
  const { name } = CHANNELS[channel];
  const chat = state.channels[channel];
  const onError = (e: Error) => toast.error(e.message);

  // The same steps as Settings → Channels, against the fake services.
  const setUp = useMutation({
    mutationFn: async () => {
      if (channel === "telegram") {
        const token = `7000000002:DEV-${who.household}`;
        const { error } = await api.PUT("/api/channels/telegram", { body: { token } });
        if (error) throw new Error("Homy refused the fake bot");
        return;
      }
      await api.POST("/api/channels/whatsapp/pair", { body: { phone: null } });
      await devPost("whatsapp/scan", { household: who.household });
      const { data } = await api.GET("/api/channels/whatsapp/pair");
      if (data?.state !== "connected") throw new Error("The fake WhatsApp did not connect");
    },
    onSuccess: refresh,
    onError,
  });
  const link = useMutation({
    mutationFn: async () => {
      const { data } = await api.POST("/api/channels/link-codes", {
        body: {
          channel,
          lang: document.documentElement.lang,
          tz: Intl.DateTimeFormat().resolvedOptions().timeZone,
        },
      });
      if (!data) throw new Error("Homy gave no link code");
      await devPost("send", {
        ...who,
        channel,
        text: `${channel === "telegram" ? "/start" : "link"} ${data.code}`,
      });
    },
    onSuccess: refresh,
    onError,
  });

  if (!state.channels_allowed)
    return <Notice>The owner turned chat channels off for this member.</Notice>;
  if (!chat.configured)
    return (
      <Notice>
        <p>This household has no {name} yet.</p>
        {owner ? (
          <Button size="sm" disabled={setUp.isPending} onClick={() => setUp.mutate()}>
            Set up {name}
          </Button>
        ) : (
          <p>Its owner can set it up from their own tab.</p>
        )}
      </Notice>
    );
  if (!chat.linked)
    return (
      <Notice>
        <p>This chat isn't linked to the member yet.</p>
        <Button size="sm" disabled={link.isPending} onClick={() => link.mutate()}>
          Link this chat
        </Button>
      </Notice>
    );
  if (!state.ai)
    return (
      <Notice>
        <p>
          The agent has no AI: add <code>ANTHROPIC_API_KEY=…</code> to <code>.env</code> and restart{" "}
          <code>pnpm server</code>, or add a provider in Household settings → AI.
        </p>
      </Notice>
    );
  return null;
}

export function ChatDevice({
  who,
  channel,
  state,
  owner,
  onClose,
}: {
  who: Simulation;
  channel: Channel;
  state: DevState;
  owner: boolean;
  onClose: () => void;
}) {
  const refresh = useRefresh();
  const { name, icon } = CHANNELS[channel];
  const chat = state.channels[channel];
  const [text, setText] = useState("");
  const [files, setFiles] = useState<File[]>([]);
  const picker = useRef<HTMLInputElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  const send = useMutation({
    mutationFn: async (m: { text: string; files: File[] }) =>
      devPost("send", {
        ...who,
        channel,
        text: m.text,
        files: await Promise.all(m.files.map(readFile)),
      }),
    onSuccess: refresh,
    onError: (e) => toast.error(e.message),
  });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!text.trim() && !files.length) return;
    send.mutate(
      { text: text.trim(), files },
      {
        // A message that failed stays in the field.
        onSuccess: () => {
          setText("");
          setFiles([]);
        },
      },
    );
  };

  useEffect(() => {
    input.current?.focus();
  }, []);
  const last = chat.messages.at(-1)?.at;
  // biome-ignore lint/correctness/useExhaustiveDependencies: scrolls when a message arrives
  useEffect(() => {
    if (list.current) list.current.scrollTop = list.current.scrollHeight;
  }, [last, chat.typing]);

  return (
    <DevicePanel name={name} detail={`Chat ${chat.phone}`} icon={icon} onClose={onClose}>
      <Setup who={who} channel={channel} state={state} owner={owner} />
      <div ref={list} className="min-h-0 flex-1 overflow-y-auto p-3">
        <ul className="grid gap-2" aria-label="Messages">
          {chat.messages.map((m) => (
            <Bubble
              key={m.at}
              message={m}
              onResend={(again) => send.mutate({ text: again, files: [] })}
            />
          ))}
        </ul>
        {chat.typing && (
          <p role="status" className="mt-2 text-xs text-muted-foreground">
            Homy is typing…
          </p>
        )}
      </div>
      {files.length > 0 && (
        <ul className="flex flex-wrap gap-1 px-3 pb-2" aria-label="Attached files">
          {files.map((f) => (
            <li key={`${f.name}${f.size}${f.lastModified}`}>
              <Button
                variant="secondary"
                size="xs"
                aria-label={`Remove ${f.name}`}
                onClick={() => setFiles(files.filter((x) => x !== f))}
              >
                <span className="max-w-40 truncate">{f.name}</span> <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={submit} className="flex items-center gap-1 border-t p-2">
        <input
          ref={picker}
          type="file"
          multiple
          hidden
          aria-label={`Files for ${name}`}
          onChange={(e) => {
            setFiles([...files, ...(e.target.files ?? [])]);
            e.target.value = "";
          }}
        />
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label="Attach files"
          onClick={() => picker.current?.click()}
        >
          <Paperclip />
        </Button>
        <Input
          ref={input}
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Message"
          aria-label={`Message on ${name}`}
        />
        <Button type="submit" size="icon" aria-label="Send" disabled={send.isPending}>
          <Send />
        </Button>
      </form>
    </DevicePanel>
  );
}
