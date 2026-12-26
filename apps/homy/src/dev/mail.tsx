import { useApi } from "@homy/core";
import { useMutation } from "@tanstack/react-query";
import { Mail, Paperclip } from "lucide-react";
import { type FormEvent, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { type DevState, devPost, readFile, useRefresh } from "./api";
import { DevicePanel, Notice } from "./panel";

/** Checks the member's connected mailboxes now instead of at the next poll. */
export function useCheckMail() {
  const api = useApi();
  return async () => {
    const { data } = await api.GET("/api/connections");
    const boxes = (data ?? []).filter((c) => c.services.includes("mail"));
    for (const c of boxes)
      await api.POST("/api/connections/{id}/check", { params: { path: { id: c.id } } });
    return boxes.length;
  };
}

/** Connects the member's address on the fake mail server, reading everything it receives. */
function Connect({ mail }: { mail: DevState["mail"] }) {
  const api = useApi();
  const refresh = useRefresh();
  const connect = useMutation({
    mutationFn: async () => {
      const server = (port: number) => ({ host: "127.0.0.1", port, tls: false });
      const { error } = await api.POST("/api/connections", {
        body: {
          provider: "other",
          account: mail.address,
          password: mail.password,
          services: ["mail"],
          servers: { imap: server(mail.imap_port), smtp: server(mail.smtp_port) },
          mail: { lookback_days: 60, monitors: [{ kind: "bills" }, { kind: "documents" }] },
        },
      });
      if (error) throw new Error((error as { message?: string }).message ?? "Homy refused it");
    },
    onSuccess: refresh,
    onError: (e) => toast.error(e.message),
  });
  return (
    <Notice>
      <p>Homy doesn't read this member's mail yet.</p>
      <Button size="sm" disabled={connect.isPending} onClick={() => connect.mutate()}>
        Connect fake mailbox
      </Button>
    </Notice>
  );
}

function Compose({ address }: { address: string }) {
  const checkMail = useCheckMail();
  const [files, setFiles] = useState<File[]>([]);
  const deliver = useMutation({
    mutationFn: async (form: FormData) => {
      await devPost("mail", {
        to: address,
        from: form.get("from"),
        subject: form.get("subject"),
        text: form.get("text"),
        files: await Promise.all(files.map(readFile)),
      });
      return checkMail();
    },
    onSuccess: (boxes) =>
      toast.success(boxes ? "Delivered: Homy is reading it" : "Delivered to the fake mailbox"),
    onError: (e) => toast.error(e.message),
  });
  const submit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = e.currentTarget;
    deliver.mutate(new FormData(form), {
      onSuccess: () => {
        form.reset();
        setFiles([]);
      },
    });
  };
  return (
    <form onSubmit={submit} className="grid gap-3 p-4">
      <div className="grid gap-1.5">
        <Label htmlFor="dev-mail-from">From</Label>
        <Input
          id="dev-mail-from"
          name="from"
          required
          defaultValue="Swisscom <rechnung@swisscom.ch>"
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor="dev-mail-subject">Subject</Label>
        <Input id="dev-mail-subject" name="subject" required />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor="dev-mail-text">Text</Label>
        <Textarea id="dev-mail-text" name="text" rows={4} />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor="dev-mail-files">
          <Paperclip className="size-3.5" /> Attachments
        </Label>
        <Input
          key={files.length ? "chosen" : "none"}
          id="dev-mail-files"
          type="file"
          multiple
          onChange={(e) => e.target.files?.length && setFiles([...e.target.files])}
        />
        {files.length > 0 && (
          <p className="text-xs text-muted-foreground">{files.map((f) => f.name).join(", ")}</p>
        )}
      </div>
      <Button type="submit" disabled={deliver.isPending}>
        Deliver
      </Button>
    </form>
  );
}

export function MailDevice({ mail, onClose }: { mail: DevState["mail"]; onClose: () => void }) {
  return (
    <DevicePanel name="Mail" detail={mail.address} icon={Mail} onClose={onClose}>
      {!mail.connected && <Connect mail={mail} />}
      <Tabs defaultValue="sent" className="min-h-0 flex-1 gap-0">
        <TabsList className="mx-3 mt-3">
          <TabsTrigger value="sent">From Homy</TabsTrigger>
          <TabsTrigger value="deliver">Deliver a mail</TabsTrigger>
        </TabsList>
        <TabsContent value="sent" className="min-h-0 overflow-y-auto p-3">
          {mail.messages.length === 0 && (
            <p className="p-2 text-muted-foreground">Homy sent this member no mail yet.</p>
          )}
          {[...mail.messages].reverse().map((m) => (
            <details key={`${m.at}${m.subject}`} className="border-b py-2">
              <summary className="cursor-pointer">
                <span className="font-medium">{m.subject || "(no subject)"}</span>
                <time className="block text-xs text-muted-foreground">
                  {new Date(m.at).toLocaleString()}
                </time>
              </summary>
              <p className="mt-2 break-words whitespace-pre-wrap">{m.text}</p>
              {m.attachments.length > 0 && (
                <p className="mt-2 text-xs text-muted-foreground">{m.attachments.join(", ")}</p>
              )}
            </details>
          ))}
        </TabsContent>
        <TabsContent value="deliver" className="min-h-0 overflow-y-auto">
          <Compose address={mail.address} />
        </TabsContent>
      </Tabs>
    </DevicePanel>
  );
}
