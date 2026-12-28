import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type Signature = Schemas["Signature"];
/** Lines on a pad of this size: x and y of their points, one after the other. */
export type SignatureDrawing = Schemas["Drawing"];

/** How many signatures a member keeps. */
export const MAX_SIGNATURES = 5;

const useKey = () => ["signatures", useSession((s) => s.householdId)];

/** The signatures the member keeps. Nobody else sees them. */
export function useSignatures() {
  const api = useApi();
  return useQuery({
    queryKey: useKey(),
    queryFn: async () => unwrap(await api.GET("/api/me/signatures")),
  });
}

export function useAddSignature() {
  const api = useApi();
  const qc = useQueryClient();
  const queryKey = useKey();
  return useMutation({
    mutationFn: async (body: SignatureDrawing) =>
      unwrap(await api.POST("/api/me/signatures", { body })),
    onSettled: () => qc.invalidateQueries({ queryKey }),
  });
}

export function useDeleteSignature() {
  const api = useApi();
  const qc = useQueryClient();
  const queryKey = useKey();
  return useMutation({
    mutationFn: async (id: string) => {
      unwrap(await api.DELETE("/api/me/signatures/{id}", { params: { path: { id } } }));
    },
    onSettled: () => qc.invalidateQueries({ queryKey }),
  });
}
