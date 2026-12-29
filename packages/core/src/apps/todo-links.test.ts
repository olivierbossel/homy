import { describe, expect, it } from "vitest";
import { sharedTodoUrl, type TodoShareLink, todoShareUrl } from "./todo-links";

describe("links to lists", () => {
  const link = { token: "ht_1", url: null } as TodoShareLink;

  it("opens on the server's public address, else where the app is", () => {
    expect(todoShareUrl(link, "http://homy.local/")).toBe("http://homy.local/t/ht_1");
    const known = { ...link, url: "https://homy.example/t/ht_1" };
    expect(todoShareUrl(known, "http://homy.local")).toBe("https://homy.example/t/ht_1");
  });

  it("gives what the password opened with every call", () => {
    expect(sharedTodoUrl("http://h/", "a b")).toBe("http://h/api/t/a%20b");
    expect(sharedTodoUrl("http://h", "x", "tasks/1/done", "g&1")).toBe(
      "http://h/api/t/x/tasks/1/done?grant=g%261",
    );
  });
});
