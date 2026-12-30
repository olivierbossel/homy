import { QueryObserver } from "@tanstack/react-query";
import { expect, test } from "vitest";
import { HomyQueryClient } from "./query-client";

/** A query on the page, whose answers are given by hand. */
function page() {
  const client = new HomyQueryClient();
  const asked: ((answer: string) => void)[] = [];
  const query = {
    queryKey: ["tax", 2025],
    queryFn: () => new Promise<string>((answer) => asked.push(answer)),
  };
  const observer = new QueryObserver(client, query);
  const stop = observer.subscribe(() => {});
  return { client, asked, query, observer, stop };
}

test("a refresh during the first load asks again, and the late answer is ignored", async () => {
  const { client, asked, query, observer, stop } = page();
  const waiting = client.ensureQueryData(query);
  const refreshed = client.invalidateQueries({ queryKey: ["tax"] });
  expect(asked).toHaveLength(2);
  asked[1]?.("after the change");
  await refreshed;
  asked[0]?.("before the change");
  expect(await waiting).toBe("after the change");
  expect(observer.getCurrentResult()).toMatchObject({ data: "after the change", isError: false });
  stop();
});

test("a refresh of something else leaves the first load alone", async () => {
  const { client, asked, observer, stop } = page();
  void client.invalidateQueries({ queryKey: ["todo"] });
  void client.invalidateQueries({ queryKey: ["tax"], refetchType: "none" });
  expect(asked).toHaveLength(1);
  asked[0]?.("first");
  await expect.poll(() => observer.getCurrentResult().data).toBe("first");
  stop();
});
