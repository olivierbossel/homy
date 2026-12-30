export interface EachResult<T, R> {
  done: { row: T; result: R }[];
  failed: { row: T; error: unknown }[];
}

/** Do the same to several rows, one after the other. One that fails doesn't stop the next ones. */
export async function runEach<T, R>(
  rows: readonly T[],
  act: (row: T) => Promise<R>,
): Promise<EachResult<T, R>> {
  const out: EachResult<T, R> = { done: [], failed: [] };
  for (const row of rows) {
    try {
      out.done.push({ row, result: await act(row) });
    } catch (error) {
      out.failed.push({ row, error });
    }
  }
  return out;
}
