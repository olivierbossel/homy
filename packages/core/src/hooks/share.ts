import { type Schemas, unwrap } from "@homy/api-client";
import { useQuery } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type ShareWays = Schemas["ShareWays"];

/** How the member can share, besides what an item itself allows (`email`: links can be sent). */
export function useShareWays(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["households", hid, "share-ways"],
    enabled,
    staleTime: 60_000,
    queryFn: async () => unwrap(await api.GET("/api/shares/ways")),
  });
}

/** Send one of the member's links by email; resolves to how many people it went to. */
export function useShareEmail() {
  const api = useApi();
  return async (input: Schemas["ShareEmail"]) =>
    unwrap(await api.POST("/api/shares/email", { body: input })).sent;
}

/** Whether `text` looks like an email address; the server has the last word. */
export const isEmailAddress = (text: string) => /^[^\s@,;<>]+@[^\s@,;<>]+\.[^\s@,;<>]+$/.test(text);

/** The addresses of what was typed or pasted (`Ana <ana@example.com>, leo@example.com`), each once,
 * and what isn't one. */
export function splitAddresses(text: string): { valid: string[]; rest: string } {
  const valid: string[] = [];
  const rest: string[] = [];
  const take = (address: string) => {
    if (!valid.some((v) => v.toLowerCase() === address.toLowerCase())) valid.push(address);
  };
  for (const part of text.split(/[,;\n]+/)) {
    const named = /^[^<>]*<([^<>]+)>\s*$/.exec(part)?.[1]?.trim();
    if (named && isEmailAddress(named)) {
      take(named);
      continue;
    }
    for (const word of part.split(/\s+/)) {
      if (!word) continue;
      if (isEmailAddress(word)) take(word);
      else rest.push(word);
    }
  }
  return { valid, rest: rest.join(" ") };
}
