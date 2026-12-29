// Several members on one page, each in a frame signed in as them (see simulation.ts).

import { useCurrentHousehold, useMembers, useSession } from "@homy/core";
import { useState } from "react";
import { MemberPicture } from "@/components/person";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useIdentity } from "./api";
import { frameName } from "./simulation";

const KEY = "homy.dev-tools.side-by-side";

export function SideBySide() {
  const signedIn = useSession((s) => !!s.token);
  const who = useIdentity();
  const owner = useCurrentHousehold()?.role === "owner";
  const members = useMembers().data;
  const [chosen, setChosen] = useState<string[] | null>(() =>
    JSON.parse(sessionStorage.getItem(KEY) ?? "null"),
  );
  if (!signedIn) return <p className="p-8">Sign in as the owner first, then reload this page.</p>;
  if (!who || !members) return null;
  if (!owner) return <p className="p-8">Only the household's owner can open this page.</p>;

  const known = chosen?.filter((id) => members.some((m) => m.user_id === id));
  // At first, me and the next member.
  const shown = known?.length
    ? known
    : [who.user, ...members.map((m) => m.user_id).filter((id) => id !== who.user)].slice(0, 2);
  return (
    <main className="flex h-dvh flex-col gap-3 p-3">
      <h1 className="sr-only">Members side by side</h1>
      <ToggleGroup
        type="multiple"
        value={shown}
        onValueChange={(ids) => {
          // Those already there keep their place, and so their page.
          const next = [
            ...shown.filter((id) => ids.includes(id)),
            ...ids.filter((id) => !shown.includes(id)),
          ];
          if (!next.length) return;
          sessionStorage.setItem(KEY, JSON.stringify(next));
          setChosen(next);
        }}
        aria-label="Members shown"
        className="self-center"
      >
        {members.map((m) => (
          <ToggleGroupItem key={m.user_id} value={m.user_id} className="px-3">
            <MemberPicture userId={m.user_id} name={m.name} />
            {m.name}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <div className="flex min-h-0 flex-1 gap-3 overflow-x-auto">
        {shown.map((id) => (
          <iframe
            key={id}
            name={frameName({ user: id, household: who.household })}
            title={members.find((m) => m.user_id === id)?.name}
            src="/"
            allow="clipboard-write"
            className="h-full min-w-96 flex-1 rounded-3xl bg-background ring-1 ring-border"
          />
        ))}
      </div>
    </main>
  );
}
