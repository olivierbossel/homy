import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { localTimeZone } from "./calendar";

export type Conversation = Schemas["Conversation"];
export type ConversationDetail = Schemas["ConversationDetail"];
export type AssistantMessage = Schemas["AssistantMessage"];

export const assistantKeys = {
  all: (hid: string | null) => ["assistant", hid] as const,
  conversation: (hid: string | null, id: string | null) => ["assistant", hid, "c", id] as const,
};

export function useConversations(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...assistantKeys.all(hid), "list"],
    queryFn: async () => unwrap(await api.GET("/api/assistant/conversations")),
    enabled,
  });
}

export function useConversation(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: assistantKeys.conversation(hid, id),
    queryFn: async () =>
      unwrap(
        await api.GET("/api/assistant/conversations/{id}", { params: { path: { id: id ?? "" } } }),
      ),
    enabled: !!id,
  });
}

/**
 * Send a message. The answer is appended to the cached conversation, and every other query is
 * refreshed, since the assistant may have added a bill, an event or shopping items.
 */
export function useSendAssistantMessage() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (arg: { conversationId: string | null; text: string }) =>
      unwrap(
        await api.POST("/api/assistant/messages", {
          body: { conversation_id: arg.conversationId, text: arg.text, tz: localTimeZone() },
        }),
      ),
    onSuccess: (r) => {
      qc.setQueryData<ConversationDetail>(
        assistantKeys.conversation(hid, r.conversation_id),
        (d) => (d ? { ...d, messages: [...d.messages, ...r.messages] } : d),
      );
      void qc.invalidateQueries({
        predicate: (q) =>
          !(q.queryKey[0] === "assistant" && q.queryKey[2] === "c") && q.queryKey[0] !== "me",
      });
    },
  });
}

export function useDeleteConversation() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.DELETE("/api/assistant/conversations/{id}", { params: { path: { id } } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: assistantKeys.all(hid) }),
  });
}

/** The MCP endpoint agents (OpenClaw, Claude Desktop…) connect to with an API token. */
export function mcpUrl(serverUrl: string): string {
  return `${serverUrl.replace(/\/$/, "")}/mcp`;
}
