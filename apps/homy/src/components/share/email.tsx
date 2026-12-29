import {
  isEmailAddress,
  splitAddresses,
  useAppEnabled,
  useContacts,
  useShareEmail,
} from "@homy/core";
import { Loader2, Send, X } from "lucide-react";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import type { AnyLink, LinkKind } from "./store";

const NEW = "new";

/**
 * Send a link by email: to whom, a few words, and which link. Without one, a new link that only
 * shows is made when it is sent (`create`).
 */
export function EmailPanel({
  kind,
  links,
  first,
  create,
  onSent,
}: {
  kind: LinkKind;
  /** The item's links; only those that work can be sent. */
  links: AnyLink[];
  /** The link chosen first. */
  first?: string;
  create?: () => Promise<{ id: string; status: string }>;
  onSent: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const send = useShareEmail();
  const usable = links.filter((l) => l.status === "active" && l.mine);
  const [picked, setPicked] = useState(first);
  const choice = usable.some((l) => l.id === picked)
    ? (picked as string)
    : picked === NEW && create
      ? NEW
      : (usable[0]?.id ?? (create ? NEW : ""));
  const link = usable.find((l) => l.id === choice);
  const [to, setTo] = useState<string[]>([]);
  const [draft, setDraft] = useState("");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const contactsOn = useAppEnabled("contacts");
  const words = draft.trim();
  const found = useContacts({ q: words }, contactsOn && words.length > 1).data;

  /** Take what is typed as addresses; what isn't one stays in the field. */
  const take = (text: string): string[] | null => {
    const { valid, rest } = splitAddresses(text);
    const next = [...to, ...valid.filter((a) => !to.includes(a))];
    setTo(next);
    setDraft(rest);
    return rest ? null : next;
  };

  const submit = async () => {
    const all = take(draft);
    if (!all) {
      toast.error(t("shares.emailInvalid", { address: splitAddresses(draft).rest }));
      field.current?.focus();
      return;
    }
    if (all.length === 0) return void field.current?.focus();
    setBusy(true);
    try {
      let linkId = choice;
      if (choice === NEW && create) {
        const made = await create();
        // Kept, so that trying again sends the same one.
        linkId = made.id;
        setPicked(made.id);
        if (made.status !== "active") {
          toast.info(t("shares.pendingHint"));
          return;
        }
      }
      const sent = await send({ kind, link_id: linkId, to: all, message: message.trim() || null });
      toast.success(t("shares.emailSent", { count: sent }));
      onSent();
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };

  if (!choice) return <p className="text-sm text-muted-foreground">{t("shares.emailNoLink")}</p>;
  return (
    <form
      className="grid grid-cols-[minmax(0,1fr)] gap-5"
      aria-label={t("shares.wayEmail")}
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-to`}>{t("shares.emailTo")}</Label>
        {to.length > 0 && (
          <ul className="flex flex-wrap gap-1.5" aria-label={t("shares.emailRecipients")}>
            {to.map((a) => (
              <li
                key={a}
                className="flex h-(--control-xs) max-w-full items-center rounded-full bg-secondary pl-3 text-sm motion-safe:animate-in motion-safe:fade-in-0 motion-safe:zoom-in-95"
              >
                <span className="truncate">{a}</span>
                <button
                  type="button"
                  data-compact
                  aria-label={t("shares.emailRemove", { address: a })}
                  className="grid size-(--control-xs) shrink-0 place-items-center rounded-full text-muted-foreground hover:text-foreground"
                  onClick={() => {
                    setTo(to.filter((x) => x !== a));
                    field.current?.focus();
                  }}
                >
                  <X className="size-3.5" />
                </button>
              </li>
            ))}
          </ul>
        )}
        <Input
          ref={field}
          id={`${id}-to`}
          type="text"
          inputMode="email"
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          list={`${id}-people`}
          value={draft}
          placeholder="ana@example.com"
          aria-describedby={`${id}-to-hint`}
          onChange={(e) => {
            const text = e.target.value;
            // A comma or a space ends an address; so does picking a contact.
            if (/[,;\s]$/.test(text) || found?.some((c) => c.emails.some((m) => m.value === text)))
              take(text);
            else setDraft(text);
          }}
          onBlur={() => words && isEmailAddress(words) && take(draft)}
          onKeyDown={(e) => {
            if (e.key !== "Enter" || !words || e.nativeEvent.isComposing) return;
            e.preventDefault();
            take(draft);
          }}
        />
        <datalist id={`${id}-people`}>
          {found?.flatMap((c) =>
            c.emails.map((m) => (
              <option key={`${c.id}-${m.value}`} value={m.value}>
                {c.name}
              </option>
            )),
          )}
        </datalist>
        <p id={`${id}-to-hint`} className="text-xs text-muted-foreground">
          {t("shares.emailToHint")}
        </p>
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-message`}>{t("shares.emailMessage")}</Label>
        <Textarea
          id={`${id}-message`}
          rows={3}
          maxLength={2000}
          value={message}
          onChange={(e) => setMessage(e.target.value)}
        />
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-1.5">
        <Label htmlFor={`${id}-link`}>{t("shares.emailLink")}</Label>
        <Select value={choice} onValueChange={setPicked}>
          <SelectTrigger id={`${id}-link`} className="w-full" aria-describedby={`${id}-link-hint`}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {usable.map((l) => (
              <SelectItem key={l.id} value={l.id}>
                {[l.name, l.allow_edit && t("shares.canEdit")].filter(Boolean).join(" · ")}
              </SelectItem>
            ))}
            {create && <SelectItem value={NEW}>{t("shares.emailNewLink")}</SelectItem>}
          </SelectContent>
        </Select>
        <p id={`${id}-link-hint`} className="text-xs text-muted-foreground empty:hidden">
          {link?.has_password && t("shares.emailPassword")}
        </p>
      </div>
      <Button type="submit" disabled={busy}>
        {busy ? <Loader2 className="animate-spin" /> : <Send />}
        {t("shares.emailSend")}
      </Button>
    </form>
  );
}
