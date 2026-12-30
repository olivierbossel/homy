import { ApiError, type ExternalApp, type ExternalCall, useOpenExternal } from "@homy/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";
import { openLink } from "@/platform/open-link";
import { sealFrames } from "./seal";

/** The colors an app gets, under the same names as here. */
const COLORS = [
  "background",
  "foreground",
  "card",
  "primary",
  "primary-foreground",
  "secondary",
  "secondary-foreground",
  "muted-foreground",
  "destructive",
  "border",
  "ring",
];

const MAX_MESSAGE = 100_000;
/** How often an open app is told what changed. */
const LOOK_MS = 10_000;
/** The height of a card on Today: three rows. */
const CARD = "h-36";

function look(language: string) {
  const root = document.documentElement;
  const css = getComputedStyle(root);
  return {
    language,
    dark: root.classList.contains("dark"),
    colors: Object.fromEntries(COLORS.map((c) => [c, css.getPropertyValue(`--${c}`).trim()])),
  };
}

/** Whether an app may ask to open this address. */
export function outside(url: unknown): url is string {
  try {
    return ["https:", "mailto:", "tel:"].includes(new URL(String(url)).protocol);
  } catch {
    return false;
  }
}

/** The sealed frame of an external app, and the only way in and out of it: a message port. */
export function ExternalFrame({
  app,
  name,
  card = false,
}: {
  app: ExternalApp;
  name: string;
  /** Its small page, for Today. */
  card?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const opened = useOpenExternal(app.manifest, card);
  const { frame, server, call } = opened;
  const [sealed, setSealed] = useState(false);
  const [left, setLeft] = useState(false);
  const [asked, setAsked] = useState<{ url: string; answer: (yes: boolean) => void } | null>(null);
  const port = useRef<MessagePort | null>(null);
  const element = useRef<HTMLIFrameElement>(null);

  useEffect(() => {
    if (server) setSealed(sealFrames(server));
  }, [server]);
  useEffect(() => () => port.current?.close(), []);

  // The theme may change while the app is open.
  useEffect(() => {
    const watch = new MutationObserver(() =>
      port.current?.postMessage({ context: look(i18n.language) }),
    );
    watch.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
    return () => watch.disconnect();
  }, [i18n]);

  // The app hears which of its collections changed: someone else may use it at the same time.
  useEffect(() => {
    if (!call) return;
    let last: Record<string, string> | null = null;
    const look = async () => {
      // The first look comes before the app loads anything: what changes after it is told.
      if (last && document.visibilityState !== "visible") return;
      // Offline or closed meanwhile: the next look says.
      const marks = (await call({ call: "marks", args: {} }).catch(() => null)) as typeof last;
      if (!marks) return;
      for (const [changed, mark] of Object.entries(marks))
        if (last && last[changed] !== mark) port.current?.postMessage({ changed });
      last = marks;
    };
    void look();
    const timer = setInterval(look, LOOK_MS);
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, [call]);

  const answer = useCallback(
    async (message: ExternalCall) => {
      if (message.call === "openLink") {
        const { url } = message.args;
        if (!outside(url)) throw new Error("this address can't be opened");
        const yes = await new Promise<boolean>((resolve) => setAsked({ url, answer: resolve }));
        if (yes) await openLink(url);
        return yes;
      }
      return call?.(message);
    },
    [call],
  );

  const loaded = async () => {
    // The app went somewhere else: whatever is there now gets nothing.
    if (port.current) {
      port.current.close();
      setLeft(true);
      return;
    }
    const { port1, port2 } = new MessageChannel();
    port.current = port1;
    port1.onmessage = async ({ data }) => {
      if (data?.key === "Escape") {
        element.current?.blur();
        document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
        return;
      }
      if (typeof data?.id !== "number" || typeof data.call !== "string") return;
      const { id } = data;
      try {
        const args = data.args ?? {};
        if (JSON.stringify(args).length > MAX_MESSAGE) throw new Error("this call is too long");
        port1.postMessage({ id, result: await answer({ call: data.call, args }) });
      } catch (e) {
        const status = e instanceof ApiError ? e.status : 0;
        port1.postMessage({ id, error: { status, message: (e as Error).message } });
      }
    };
    const me = (await call?.({ call: "me", args: {} }).catch(() => null)) as {
      name: string;
      permissions: string[];
    } | null;
    // The frame has no origin to name. Only the port goes with it, and what the app may know.
    element.current?.contentWindow?.postMessage(
      {
        homy: 1,
        context: { ...look(i18n.language), name: me?.name, permissions: me?.permissions ?? [] },
      },
      "*",
      [port2],
    );
  };

  if (opened.error || left)
    return (
      <p role="alert" className={cn("text-muted-foreground", card ? "text-sm" : "panel p-6")}>
        {t(left ? "external.left" : "external.closed")}
      </p>
    );
  if (!frame || !sealed) return <Skeleton className={cn("rounded-2xl", card ? CARD : "h-96")} />;
  const reply = (yes: boolean) => {
    asked?.answer(yes);
    setAsked(null);
  };
  return (
    <>
      <iframe
        ref={element}
        src={frame}
        title={name}
        // A card is only read: the link above it opens the app.
        tabIndex={card ? -1 : undefined}
        sandbox="allow-scripts"
        referrerPolicy="no-referrer"
        onLoad={() => void loaded()}
        className={cn("w-full rounded-2xl", card ? CARD : "h-[max(24rem,calc(100dvh-14rem))]")}
      />
      <Dialog open={!!asked} onOpenChange={(open) => !open && reply(false)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("external.link.title", { app: name })}</DialogTitle>
            <DialogDescription className="break-all">{asked?.url}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => reply(false)}>
              {t("households.cancel")}
            </Button>
            <Button onClick={() => reply(true)}>{t("external.link.open")}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
