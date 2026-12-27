import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi } from "../provider";
import { keys } from "./keys";

/** Admin area of the installation: settings, households and users (sizes only). */
export function useInstanceSettings() {
  const api = useApi();
  return useQuery({
    queryKey: keys.instance("settings"),
    queryFn: async () => unwrap(await api.GET("/api/instance/settings")),
  });
}

/** The server's version, its database and the last backup made before an update (admins). */
export function useInstanceAbout(enabled = true) {
  const api = useApi();
  return useQuery({
    queryKey: keys.instance("about"),
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/instance/about")),
  });
}

export function useUpdateInstanceSettings() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: Schemas["UpdateInstanceSettings"]) =>
      unwrap(await api.PATCH("/api/instance/settings", { body })),
    onSuccess: (data) => {
      qc.setQueryData(keys.instance("settings"), data);
      void qc.invalidateQueries({ queryKey: keys.me });
      void qc.invalidateQueries({ queryKey: ["health"] });
    },
  });
}

export function useInstanceHouseholds() {
  const api = useApi();
  return useQuery({
    queryKey: keys.instance("households"),
    queryFn: async () => unwrap(await api.GET("/api/instance/households")),
  });
}

/** Delete any household of the installation, with everything in it. */
export function useDeleteInstanceHousehold() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/instance/households/{id}", { params: { path: { id } } }));
    },
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["instance"] });
      void qc.invalidateQueries({ queryKey: keys.me });
    },
  });
}

export function useInstanceUsers() {
  const api = useApi();
  return useQuery({
    queryKey: keys.instance("users"),
    queryFn: async () => unwrap(await api.GET("/api/instance/users")),
  });
}

export function useSetUserAdmin() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, isAdmin }: { id: string; isAdmin: boolean }) =>
      unwrap(
        await api.PATCH("/api/instance/users/{id}", {
          params: { path: { id } },
          body: { is_admin: isAdmin },
        }),
      ),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: keys.instance("users") });
      void qc.invalidateQueries({ queryKey: keys.me });
    },
  });
}
