import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { localTimeZone } from "../format";
import { useApi, useSession } from "../provider";

export type ChannelStatus = Schemas["ChannelStatus"];
export type ChannelLink = Schemas["ChannelLink"];
export type LinkCode = Schemas["LinkCode"];
export type ChannelKind = "telegram" | "whatsapp";

const channelKeys = { all: (hid: string | null) => ["channels", hid] as const };

export function useChannels() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...channelKeys.all(hid), "status"],
    queryFn: async () => unwrap(await api.GET("/api/channels")),
  });
}

/** The member's linked chats; refreshed while a link code is shown so the new link appears. */
export function useChannelLinks(live = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...channelKeys.all(hid), "links"],
    queryFn: async () => unwrap(await api.GET("/api/channels/links")),
    refetchInterval: live ? 3000 : false,
  });
}

function useChannelMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => qc.invalidateQueries({ queryKey: channelKeys.all(hid) }),
  });
}

export function useSetTelegram() {
  return useChannelMutation(async (api, token: string) =>
    unwrap(await api.PUT("/api/channels/telegram", { body: { token } })),
  );
}

export function useRemoveTelegram() {
  return useChannelMutation(async (api, _: undefined) =>
    unwrap(await api.DELETE("/api/channels/telegram")),
  );
}

export function useSetWhatsapp() {
  return useChannelMutation(async (api, body: Schemas["WhatsappSetup"]) =>
    unwrap(await api.PUT("/api/channels/whatsapp", { body })),
  );
}

export function useRemoveWhatsapp() {
  return useChannelMutation(async (api, _: undefined) =>
    unwrap(await api.DELETE("/api/channels/whatsapp")),
  );
}

/** A one-time code linking a chat to the signed-in member, in their language and time zone. */
export function useCreateLinkCode() {
  return useChannelMutation(async (api, arg: { channel: ChannelKind; lang: string }) =>
    unwrap(
      await api.POST("/api/channels/link-codes", {
        body: { channel: arg.channel, lang: arg.lang, tz: localTimeZone() },
      }),
    ),
  );
}

export function useDeleteChannelLink() {
  return useChannelMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/channels/links/{id}", { params: { path: { id } } })),
  );
}

export type WhatsappPairing = Schemas["WhatsappPairing"];

/** Linking the spare phone through the WhatsApp bridge: polled while `live` (QR on screen). */
export function useWhatsappPairing(enabled: boolean, live: boolean) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const qc = useQueryClient();
  return useQuery({
    queryKey: [...channelKeys.all(hid), "pairing"],
    queryFn: async () => {
      const p = unwrap(await api.GET("/api/channels/whatsapp/pair"));
      // Linked: the household's status now says so.
      if (p.state === "connected")
        qc.invalidateQueries({ queryKey: [...channelKeys.all(hid), "status"] });
      return p;
    },
    enabled,
    refetchInterval: live ? 2000 : 30_000,
  });
}

/** Start linking the spare phone: a QR code, or a code to type when `phone` is given. */
export function usePairWhatsapp() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (phone?: string) =>
      unwrap(await api.POST("/api/channels/whatsapp/pair", { body: { phone: phone ?? null } })),
    onSuccess: (p) => qc.setQueryData([...channelKeys.all(hid), "pairing"], p),
  });
}
