import { type Schemas, unwrap } from "@homy/api-client";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useShareBase, visit } from "../hooks/file-shares";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";
import { todoKeys } from "./todo";

export type TodoShareLink = Schemas["TodoShareLink"];
export type NewTodoShare = Schemas["NewTodoShare"];
export type UpdateTodoShare = Schemas["UpdateTodoShare"];
export type SharedTodoInfo = Schemas["SharedTodoInfo"];
export type SharedTodoTasks = Schemas["SharedTodoTasks"];
export type SharedTodoTask = Schemas["SharedTodoTask"];

/** The member's links to lists (a manager's: the whole household's with `all`). */
export function useTodoShares(all = false, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("todo");
  return useQuery({
    queryKey: [...todoKeys.all(hid), "shares", all],
    enabled: on && enabled,
    queryFn: async () =>
      unwrap(await api.GET("/api/todo-shares", { params: { query: { all: all || undefined } } })),
  });
}

/** Make, change, stop, delete and (guardians) approve links to lists. */
export function useTodoShareOps() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const refresh = () => void qc.invalidateQueries({ queryKey: [...todoKeys.all(hid), "shares"] });
  const of = (id: string) => ({ path: { id } });
  return {
    create: async (body: NewTodoShare) => {
      const link = unwrap(await api.POST("/api/todo-shares", { body }));
      refresh();
      return link;
    },
    /** Its address stays the same; what is left out of `change` stays as it is. */
    update: async (id: string, change: UpdateTodoShare) => {
      const link = unwrap(
        await api.PATCH("/api/todo-shares/{id}", { params: of(id), body: change }),
      );
      refresh();
      return link;
    },
    /** Delete a link that doesn't work any more. */
    forget: async (id: string) => {
      unwrap(
        await api.DELETE("/api/todo-shares/{id}", {
          params: { ...of(id), query: { forever: true } },
        }),
      );
      refresh();
    },
    revoke: async (id: string) => {
      unwrap(await api.DELETE("/api/todo-shares/{id}", { params: of(id) }));
      refresh();
    },
    decide: async (id: string, approve: boolean) => {
      unwrap(
        await api.POST("/api/todo-shares/{id}/decision", { params: of(id), body: { approve } }),
      );
      refresh();
    },
  };
}

/** The address a link opens at: the public address when remote access has one, else `origin`. */
export const todoShareUrl = (link: Pick<TodoShareLink, "url" | "token">, origin: string): string =>
  link.url ?? `${origin.replace(/\/$/, "")}/t/${link.token}`;

// ------------------------------------------------------------ the visitor's side

/** URLs of the API behind a link, for a visitor (no account; `grant` after the password). */
export function sharedTodoUrl(
  base: string,
  token: string,
  what: "" | "unlock" | "tasks" | `tasks/${string}/done` | `files/${string}` = "",
  grant?: string | null,
): string {
  const qs = grant ? `?grant=${encodeURIComponent(grant)}` : "";
  return `${base.replace(/\/$/, "")}/api/t/${encodeURIComponent(token)}${what ? `/${what}` : ""}${qs}`;
}

/** What a link to a list shows. */
export function useSharedTodoInfo(token: string, grant: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared-todo", token, grant],
    queryFn: () => visit<SharedTodoInfo>(sharedTodoUrl(base, token, "", grant)),
    retry: false,
  });
}

/** The sections and tasks of a link; what others do shows after a few seconds. */
export function useSharedTodo(token: string, grant: string | null) {
  const base = useShareBase();
  return useQuery({
    queryKey: ["shared-todo", token, grant, "tasks"],
    queryFn: () => visit<SharedTodoTasks>(sharedTodoUrl(base, token, "tasks", grant)),
    refetchInterval: 10_000,
    retry: false,
  });
}

/** Give a link's password; resolves to the grant. */
export function useSharedTodoUnlock(token: string) {
  const base = useShareBase();
  return async (password: string) =>
    (
      await visit<{ grant: string }>(sharedTodoUrl(base, token, "unlock"), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ password }),
      })
    ).grant;
}

/** Complete and add tasks through a link that allows it. */
export function useSharedTodoOps(token: string, grant: string | null) {
  const base = useShareBase();
  const qc = useQueryClient();
  const call = async (method: string, what: "tasks" | `tasks/${string}/done`, body: object) => {
    try {
      return await visit<SharedTodoTask>(sharedTodoUrl(base, token, what, grant), {
        method,
        headers: { "content-type": "application/json" },
        body: JSON.stringify(body),
      });
    } finally {
      // Also after a refusal: the link may have changed since it was opened.
      await qc.invalidateQueries({ queryKey: ["shared-todo", token] });
    }
  };
  return {
    add: (title: string, section: string | null) =>
      call("POST", "tasks", { title, section_id: section }),
    done: (id: string, done: boolean) => call("PUT", `tasks/${id}/done`, { done }),
  };
}
