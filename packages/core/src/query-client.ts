import {
  type InvalidateOptions,
  type InvalidateQueryFilters,
  QueryClient,
} from "@tanstack/react-query";

/**
 * A query client whose refresh also counts during the first load. By itself, TanStack Query keeps the
 * request under way while a query has no data yet: what the member changed meanwhile was missing from
 * the answer, and the page kept showing it.
 */
export class HomyQueryClient extends QueryClient {
  override invalidateQueries(
    filters?: InvalidateQueryFilters,
    options?: InvalidateOptions,
  ): Promise<void> {
    const type = filters?.refetchType ?? filters?.type ?? "active";
    if (type !== "none" && options?.cancelRefetch !== false) {
      const loading = this.getQueryCache().findAll({ ...filters, type, fetchStatus: "fetching" });
      for (const query of loading) {
        // Silently: those who wait for the first answer get the new one.
        if (query.state.data === undefined && !query.isDisabled())
          void query.cancel({ silent: true });
      }
    }
    return super.invalidateQueries(filters, options);
  }
}
