// The Dev button and its simulated devices. Development only: main.tsx loads this module behind
// `import.meta.env.DEV`, so it is never in a build. English only, for the same reason.
import { useApi, useCurrentHousehold, useHomy, useMe, useMembers, useSession } from "@homy/core";
import { Archive, Columns2, FlaskConical, Mail, Play, TriangleAlert } from "lucide-react";
import { Component, type ReactNode, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { MemberPicture } from "@/components/person";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { deviceStorage } from "@/platform/storage";
import {
  answered,
  type Channel,
  type DevState,
  devPost,
  type Outage,
  openSession,
  toolsOn,
  useDevState,
  useFakes,
  useIdentity,
  useRefresh,
} from "./api";
import { CHANNELS, ChatDevice } from "./chat";
import { MailDevice, useCheckMail } from "./mail";
import { type Simulation, simulation, simulationUrl } from "./simulation";
import { Snapshots } from "./snapshots";

type Device = Channel | "mail";
const DEVICES: Device[] = ["whatsapp", "telegram", "mail"];
const LABEL: Record<Device, string> = { whatsapp: "WhatsApp", telegram: "Telegram", mail: "Mail" };

/** A value this tab remembers across reloads. */
function useTabValue<T>(key: string, initial: T) {
  const full = `homy.dev-tools.${simulation?.user ?? "me"}.${key}`;
  const [value, setValue] = useState<T>(() =>
    JSON.parse(sessionStorage.getItem(full) ?? JSON.stringify(initial)),
  );
  return [
    value,
    (v: T) => {
      sessionStorage.setItem(full, JSON.stringify(v));
      setValue(v);
    },
  ] as const;
}

const arrivals = (state: DevState, d: Device) =>
  d === "mail"
    ? state.mail.messages.map((m) => m.at)
    : state.channels[d].messages.filter((m) => m.from === "homy").map((m) => m.at);

/** How many messages arrived on each closed device since it was last open. */
function useUnread(state: DevState | undefined, open: Device[]) {
  const key = (d: Device) => `homy.dev-tools.seen.${d}`;
  const [, redraw] = useState(0);
  useEffect(() => {
    if (!state) return;
    let changed = false;
    for (const d of DEVICES) {
      const latest = Math.max(0, ...arrivals(state, d));
      const seen = deviceStorage.getItem(key(d));
      if ((seen === null || open.includes(d)) && seen !== String(latest)) {
        deviceStorage.setItem(key(d), String(latest));
        changed = true;
      }
    }
    if (changed) redraw((n) => n + 1);
  });
  return (d: Device) => {
    const seen = deviceStorage.getItem(key(d));
    if (!state || seen === null || open.includes(d)) return 0;
    return arrivals(state, d).filter((at) => at > Number(seen)).length;
  };
}

/** Names the member this tab simulates, on screen and in the tab's title. */
function SimulationStrip() {
  const me = useMe().data;
  const household = useCurrentHousehold();
  const name = me?.user.name;
  useEffect(() => {
    if (name) document.title = `${name} · Homy`;
  }, [name]);
  if (!name) return null;
  return (
    <p
      role="note"
      className="pointer-events-none fixed top-0 left-1/2 z-40 -translate-x-1/2 rounded-b-xl bg-primary px-3 py-0.5 text-xs text-primary-foreground"
    >
      Simulating {name} · {household?.profile === "adult" ? household.role : household?.profile}
    </p>
  );
}

/** A simulated tab whose session ended (the data was restored or rebuilt) opens a new one. */
function useKeepSimulating() {
  const { session } = useHomy();
  const signedOut = useSession((s) => s.hydrated && !s.token);
  const last = useRef(0);
  useEffect(() => {
    if (!simulation || !signedOut || Date.now() - last.current < 5000) return;
    last.current = Date.now();
    openSession(simulation).then(
      ({ token }) => {
        session.getState().setHousehold(simulation?.household ?? null);
        session.getState().signIn(token);
      },
      (e: Error) => toast.error(`Could not simulate this member: ${e.message}`),
    );
  }, [signedOut, session]);
}

/** Runs `work`, then says how it went. */
const report = (work: Promise<string>) =>
  work.then(
    (done) => toast.success(done),
    (e: Error) => toast.error(e.message),
  );

/** What Homy does on a schedule, for this member and now. */
function RunNow() {
  const api = useApi();
  const checkMail = useCheckMail();
  const digest = async () => {
    answered(await api.POST("/api/me/digest/send"));
    return "Digest sent";
  };
  const mail = async () => {
    const boxes = await checkMail();
    return boxes ? "Homy is reading the mail" : "This member has no mailbox connected";
  };
  // Homy sends due reminders every minute: one that is due now arrives within the minute.
  const reminder = async () => {
    answered(
      await api.POST("/api/events", {
        body: {
          title: "Test reminder",
          starts_at: new Date().toISOString(),
          tz: Intl.DateTimeFormat().resolvedOptions().timeZone,
          reminders: [0],
        },
      }),
    );
    return "Added a “Test reminder” event: its reminder arrives within a minute";
  };
  return (
    <DropdownMenuSub>
      <DropdownMenuSubTrigger>
        <Play /> Run now
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent>
        <DropdownMenuItem onSelect={() => report(digest())}>Send my digest</DropdownMenuItem>
        <DropdownMenuItem onSelect={() => report(mail())}>Check my mail</DropdownMenuItem>
        <DropdownMenuItem onSelect={() => report(reminder())}>
          Send a test reminder
        </DropdownMenuItem>
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  );
}

const OUTAGES: Record<Outage, string> = {
  telegram: "Telegram is down",
  whatsapp: "WhatsApp is down",
  mailbox: "My mailbox refuses the password",
  mail: "Mail to me is refused",
};

function Outages({ who, state }: { who: Simulation; state: DevState }) {
  const refresh = useRefresh();
  const set = (kind: Outage, on: boolean) =>
    report(
      devPost("failures", { ...who, kind, on }).then(() => {
        void refresh();
        if (on) return `${OUTAGES[kind]} (simulated)`;
        // Homy waits longer between tries while Telegram fails, up to a minute.
        return kind === "telegram" ? "Telegram is back: Homy notices within a minute" : "Back";
      }),
    );
  return (
    <DropdownMenuSub>
      <DropdownMenuSubTrigger>
        <TriangleAlert /> Outages
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent>
        {(Object.keys(OUTAGES) as Outage[]).map((kind) => (
          <DropdownMenuCheckboxItem
            key={kind}
            checked={state.failures.includes(kind)}
            onCheckedChange={(on) => set(kind, on === true)}
          >
            {OUTAGES[kind]}
          </DropdownMenuCheckboxItem>
        ))}
        <DropdownMenuSeparator />
        <DropdownMenuItem
          onSelect={() =>
            report(
              devPost("whatsapp/unlink", { household: who.household }).then(
                () => "The phone dropped Homy: link it again in Household settings → Channels",
              ),
            )
          }
        >
          Unlink the WhatsApp phone
        </DropdownMenuItem>
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  );
}

function Tools({ who }: { who: Simulation }) {
  const household = useCurrentHousehold();
  const owner = household?.role === "owner";
  const members = useMembers().data ?? [];
  const [open, setOpen] = useTabValue<Device[]>("open", []);
  const state = useDevState(who, open.length > 0).data;
  const unread = useUnread(state, open);
  const trigger = useRef<HTMLButtonElement>(null);
  const opening = useRef<Device | null>(null);
  const [snapshots, setSnapshots] = useState(false);
  if (!owner && !simulation) return null;

  const total = DEVICES.reduce((n, d) => n + unread(d), 0);
  const close = (d: Device) => {
    setOpen(open.filter((x) => x !== d));
    trigger.current?.focus();
  };
  return (
    <>
      {state && open.length > 0 && (
        <div className="pointer-events-none fixed inset-x-0 bottom-32 z-40 flex flex-row-reverse items-end gap-3 overflow-x-auto p-4 lg:bottom-16">
          {open.map((d) =>
            d === "mail" ? (
              <MailDevice key={d} mail={state.mail} onClose={() => close(d)} />
            ) : (
              <ChatDevice
                key={d}
                who={who}
                channel={d}
                state={state}
                owner={owner}
                onClose={() => close(d)}
              />
            ),
          )}
        </div>
      )}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            ref={trigger}
            variant="outline"
            className="fixed right-4 bottom-24 z-40 rounded-full shadow-md lg:bottom-7"
          >
            <FlaskConical /> Dev
            {!!state?.failures.length && (
              <>
                <TriangleAlert className="text-brand" />
                <span className="sr-only">, {state.failures.length} simulated outages</span>
              </>
            )}
            {total > 0 && (
              <span className="rounded-full bg-brand px-1.5 text-xs text-white">
                {total}
                <span className="sr-only"> new messages</span>
              </span>
            )}
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="end"
          side="top"
          className="w-64"
          // Not back to the button: to the message field of the chat just opened.
          onCloseAutoFocus={(e) => {
            const field = document.getElementById(`dev-message-${opening.current}`);
            opening.current = null;
            if (!field) return;
            e.preventDefault();
            field.focus();
          }}
        >
          <DropdownMenuLabel>Devices</DropdownMenuLabel>
          {DEVICES.map((d) => {
            const Icon = d === "mail" ? Mail : CHANNELS[d].icon;
            const n = unread(d);
            return (
              <DropdownMenuCheckboxItem
                key={d}
                checked={open.includes(d)}
                onCheckedChange={(on) => {
                  opening.current = on ? d : null;
                  setOpen(on ? [d, ...open] : open.filter((x) => x !== d));
                }}
              >
                <Icon /> {LABEL[d]}
                {n > 0 && <span className="text-xs text-muted-foreground">{n} new</span>}
              </DropdownMenuCheckboxItem>
            );
          })}
          <DropdownMenuSeparator />
          <DropdownMenuLabel>Open a tab as…</DropdownMenuLabel>
          {members
            .filter((m) => m.user_id !== who.user)
            .map((m) => (
              <DropdownMenuItem
                key={m.user_id}
                onSelect={() =>
                  window.open(
                    simulationUrl({ user: m.user_id, household: who.household }),
                    "_blank",
                    "noopener",
                  )
                }
              >
                <MemberPicture userId={m.user_id} name={m.name} /> {m.name}
                <span className="ml-auto text-xs text-muted-foreground">
                  {m.profile === "adult" ? m.role : m.profile}
                </span>
              </DropdownMenuItem>
            ))}
          <DropdownMenuItem onSelect={() => window.open("/dev/side-by-side", "_blank", "noopener")}>
            <Columns2 /> Side by side
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <RunNow />
          {state && <Outages who={who} state={state} />}
          <DropdownMenuItem onSelect={() => setSnapshots(true)}>
            <Archive /> Snapshots…
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Snapshots who={who} open={snapshots} onOpenChange={setSnapshots} />
    </>
  );
}

function WithFakes() {
  const fakes = useFakes();
  const who = useIdentity();
  useKeepSimulating();
  return (
    <>
      {simulation && <SimulationStrip />}
      {fakes && who && <Tools who={who} />}
    </>
  );
}

/** A bug in these tools must not take the app down with them. */
class Contained extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError = () => ({ failed: true });
  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <Button
        variant="destructive"
        className="fixed right-4 bottom-24 z-40 rounded-full lg:bottom-7"
        onClick={() => this.setState({ failed: false })}
      >
        Dev tools crashed: retry
      </Button>
    );
  }
}

export default function DevTools() {
  // The side by side page has none of its own: each member on it does.
  const page = window.location.pathname.startsWith("/dev/");
  if ((!toolsOn && !simulation) || page) return null;
  return (
    <Contained>
      <WithFakes />
    </Contained>
  );
}
