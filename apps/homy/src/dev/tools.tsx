// The Dev button and its simulated devices. Development only: main.tsx loads this module behind
// `import.meta.env.DEV`, so it is never in a build. English only, for the same reason.
import { useCurrentHousehold, useHomy, useMe, useMembers, useSession } from "@homy/core";
import { FlaskConical, Mail, UserRound } from "lucide-react";
import { Component, type ReactNode, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { deviceStorage } from "@/platform/storage";
import {
  type Channel,
  type DevState,
  openSession,
  toolsOn,
  useDevState,
  useFakes,
  useIdentity,
} from "./api";
import { CHANNELS, ChatDevice } from "./chat";
import { MailDevice } from "./mail";
import { type Simulation, simulation, simulationUrl } from "./simulation";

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

function Tools({ who }: { who: Simulation }) {
  const household = useCurrentHousehold();
  const owner = household?.role === "owner";
  const members = useMembers().data ?? [];
  const [open, setOpen] = useTabValue<Device[]>("open", []);
  const state = useDevState(who, open.length > 0).data;
  const unread = useUnread(state, open);
  const trigger = useRef<HTMLButtonElement>(null);
  const opening = useRef(false);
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
          // An opened device takes the focus itself.
          onCloseAutoFocus={(e) => {
            if (opening.current) e.preventDefault();
            opening.current = false;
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
                  opening.current = on === true;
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
                <UserRound /> {m.name}
                <span className="ml-auto text-xs text-muted-foreground">
                  {m.profile === "adult" ? m.role : m.profile}
                </span>
              </DropdownMenuItem>
            ))}
        </DropdownMenuContent>
      </DropdownMenu>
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
  if (!toolsOn && !simulation) return null;
  return (
    <Contained>
      <WithFakes />
    </Contained>
  );
}
