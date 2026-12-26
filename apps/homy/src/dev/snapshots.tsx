import { useQuery } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { deviceStorage } from "@/platform/storage";
import { devGet, devPost } from "./api";
import type { Simulation } from "./simulation";

interface List {
  available: boolean;
  items: { name: string; at: string }[];
}

/** Puts the page on the restored data. The session may be newer than it, so it gets a new one. */
function reopen(token: string | null) {
  const saved = JSON.parse(deviceStorage.getItem("homy.session") ?? "{}");
  deviceStorage.setItem("homy.session", JSON.stringify({ ...saved, token }));
  window.location.reload();
}

export function Snapshots({
  who,
  open,
  onOpenChange,
}: {
  who: Simulation;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const list = useQuery({
    queryKey: ["dev", "snapshots"],
    queryFn: () => devGet<List>("snapshots"),
    enabled: open,
    staleTime: 0,
  });
  const [name, setName] = useState("");
  /** What runs, in words; nothing else can start meanwhile. */
  const [busy, setBusy] = useState("");
  const [asking, setAsking] = useState<{ name: string; action: "restore" | "delete" } | null>(null);

  // Plain calls, not hooks: the API stops meanwhile, and the page around this may go away.
  const run = async (doing: string, work: () => Promise<unknown>) => {
    setBusy(doing);
    setAsking(null);
    try {
      await work();
    } catch (e) {
      toast.error((e as Error).message);
    }
    setBusy("");
    void list.refetch();
  };
  const save = (e: FormEvent) => {
    e.preventDefault();
    void run(`Saving ${name}…`, async () => {
      await devPost("snapshots/save", { name });
      setName("");
      toast.success(`Saved ${name}`);
    });
  };
  const confirmed = () => {
    if (!asking) return;
    const { name, action } = asking;
    if (action === "delete")
      void run(`Deleting ${name}…`, () => devPost("snapshots/delete", { name }));
    else
      void run(`Restoring ${name}…`, async () => {
        const { token } = await devPost<{ token: string | null }>("snapshots/restore", {
          name,
          ...who,
        });
        reopen(token);
      });
  };

  return (
    <Dialog open={open} onOpenChange={(o) => !busy && onOpenChange(o)}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Snapshots</DialogTitle>
          <DialogDescription>
            The development database and files, as they were. The server restarts each time.
          </DialogDescription>
        </DialogHeader>
        {list.data && !list.data.available ? (
          <p>This server can't save its data.</p>
        ) : (
          <>
            <ul className="grid gap-1">
              {list.data?.items.map((s) => (
                <li key={s.name} className="flex min-h-10 items-center gap-2">
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-medium">{s.name}</span>
                    <time className="block text-xs text-muted-foreground">
                      {new Date(s.at).toLocaleString()}
                    </time>
                  </span>
                  {asking?.name === s.name ? (
                    <>
                      <span className="text-xs">
                        {asking.action === "restore" ? "Replace today's data?" : "Delete it?"}
                      </span>
                      <Button size="sm" variant="destructive" autoFocus onClick={confirmed}>
                        {asking.action === "restore" ? "Replace" : "Delete"}
                      </Button>
                      <Button size="sm" variant="ghost" onClick={() => setAsking(null)}>
                        Cancel
                      </Button>
                    </>
                  ) : (
                    (["restore", "delete"] as const).map((action) => (
                      <Button
                        key={action}
                        size="sm"
                        variant={action === "restore" ? "secondary" : "ghost"}
                        disabled={!!busy}
                        aria-label={`${action === "restore" ? "Restore" : "Delete"} ${s.name}`}
                        onClick={() => setAsking({ name: s.name, action })}
                      >
                        {action === "restore" ? "Restore" : "Delete"}
                      </Button>
                    ))
                  )}
                </li>
              ))}
            </ul>
            {list.data?.items.length === 0 && (
              <p className="text-muted-foreground">No snapshots yet.</p>
            )}
            <form onSubmit={save} className="flex gap-2">
              <Input
                value={name}
                onChange={(e) => setName(e.target.value.toLowerCase().replace(/[^a-z0-9_]/g, "_"))}
                placeholder="before_the_move"
                aria-label="Name of the snapshot"
                maxLength={30}
                required
              />
              <Button type="submit" disabled={!!busy || !name}>
                Save now
              </Button>
            </form>
            <p role="status" className="min-h-5 text-xs text-muted-foreground">
              {busy}
            </p>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}
