// The household: Olivier sets the server up and invites the family the way the app does.
import type { Member, Seed } from "./context.ts";
import { client, type Row } from "./lib/api.ts";
import { ORDER, USERS, type UserKey } from "./users.ts";

interface Auth {
  token: string;
  user: { id: string };
}

export async function household(log: Seed["log"], warn: Seed["warn"]): Promise<Seed> {
  const anon = client();
  const users = {} as Record<UserKey, Member>;
  const signUp = async (key: UserKey, invite?: string) => {
    const u = USERS[key];
    const r = await anon.post<Auth>("/api/auth/register", {
      email: u.email,
      name: u.name,
      password: u.password,
      ...(invite ? { invite_code: invite } : { household_name: "Bossel" }),
    });
    const api = client(r.token);
    users[key] = { ...u, key, id: r.user.id, token: r.token, api };
    await api.patch("/api/me/preferences", {
      language: u.language,
      time_zone: "Europe/Zurich",
      theme: "system",
    });
    log(`${u.name} <${u.email}> (${u.profile === "child" ? "child" : u.role})`);
  };

  const [owner, ...others] = ORDER;
  if (!owner) throw new Error("no users");
  await signUp(owner);
  const olivier = users[owner].api;
  // Every app on, as the app picker does.
  const catalog = await olivier.get<{ id: string }[]>("/api/apps/catalog");
  await olivier.put("/api/households/current/apps", { enabled: catalog.map((a) => a.id) });
  for (const key of others) {
    const u = USERS[key];
    const invite = await olivier.post<{ code: string }>("/api/households/current/invites", {
      role: "member",
      profile: u.profile,
    });
    await signUp(key, invite.code);
  }
  const me = await olivier.get<{ current_household_id: string }>("/api/me");

  const seed: Seed = {
    users,
    householdId: me.current_household_id,
    ids: new Map(),
    log,
    warn,
  };

  // A Space for the parents, next to Family and each member's own.
  const parents = await olivier.post<Row>("/api/spaces", {
    name: "Parents",
    color: "teal",
    icon: "heart",
    members: [{ user_id: users.gisele.id, role: "edit" }],
  });
  seed.ids.set("space:parents", parents.id);
  log("Spaces: Family, Parents, and one per member");
  return seed;
}
