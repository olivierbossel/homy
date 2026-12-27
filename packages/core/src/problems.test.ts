import { ApiError, type Schemas } from "@homy/api-client";
import { describe, expect, it } from "vitest";
import { createProblems, frames } from "./problems";
import { createSessionStore } from "./session";
import { memoryStorage } from "./storage";

const settle = () => new Promise((r) => setTimeout(r, 0));

function setup(answer: () => number | Error = () => 204) {
  let time = 1_000_000;
  const storage = memoryStorage();
  const session = createSessionStore(memoryStorage());
  const sent: Schemas["AppErrors"][] = [];
  const problems = createProblems(
    {
      version: "1.2.0",
      platform: "web",
      screen: () => ({ path: "/shopping", app: "shopping" }),
    },
    storage,
    () => time,
  );
  problems.connect(session, async (body) => {
    const a = answer();
    if (a instanceof Error) throw a;
    sent.push(body);
    return a;
  });
  return {
    problems,
    session,
    storage,
    sent,
    pass: (ms: number) => {
      time += ms;
    },
  };
}

describe("problems", () => {
  it("wait for a session, then for the server's next answer", async () => {
    const { problems, session, sent } = setup();
    problems.capture("error", new Error("broken"));
    await settle();
    expect(sent).toHaveLength(0);
    session.getState().signIn("hs_x");
    problems.heard({ method: "GET", status: 200, trace: "t0" });
    await settle();
    expect(sent[0]?.errors[0]).toMatchObject({ message: "broken", screen: "/shopping", times: 1 });
    expect(JSON.stringify(sent)).not.toContain("household");
  });

  it("stay on the device while the server is away, also after a restart", async () => {
    let away = true;
    const s = setup(() => (away ? new TypeError("Failed to fetch") : 204));
    s.session.getState().signIn("hs_x");
    s.problems.capture("crash", new Error("broken"));
    await settle();
    expect(s.sent).toHaveLength(0);
    expect(await s.storage.getItem("homy.problems")).toContain("broken");
    away = false;
    s.problems.heard({ method: "GET", status: 200, trace: null });
    await settle();
    expect(s.sent).toHaveLength(1);
    expect(await s.storage.getItem("homy.problems")).toBe("[]");
  });

  it("count the same error once a minute", async () => {
    const { problems, session, sent, pass } = setup();
    session.getState().signIn("hs_x");
    for (let i = 0; i < 5; i++) problems.capture("error", new Error("again"));
    await settle();
    problems.capture("error", new Error("again"));
    await settle();
    expect(sent.flatMap((s) => s.errors).map((e) => e.message)).toEqual(["again"]);
    pass(61_000);
    problems.capture("error", new Error("again"));
    await settle();
    expect(sent).toHaveLength(2);
  });

  it("leave out what the server knows and what isn't a bug", async () => {
    const { problems, session, sent, pass } = setup();
    session.getState().signIn("hs_x");
    problems.failed(new ApiError(400, "validation", "a name is required"));
    problems.failed(new TypeError("Failed to fetch"));
    expect(problems.justFailed()).toBe(false);
    problems.failed(new ApiError(500, "internal", "internal error"));
    expect(problems.justFailed()).toBe(true);
    await settle();
    expect(sent).toHaveLength(0);
    pass(5_000);
    expect(problems.justFailed()).toBe(false);
    problems.failed(new TypeError("x.map is not a function"));
    await settle();
    expect(sent[0]?.errors[0]?.kind).toBe("request");
  });

  it("remember changes and failures, not reads, and forget them at sign-out", () => {
    const { problems, session } = setup();
    session.getState().signIn("hs_x");
    problems.heard({ method: "GET", status: 200, trace: "read" });
    problems.heard({ method: "POST", status: 200, trace: "change" });
    problems.heard({ method: "GET", status: 500, trace: "failure" });
    expect(problems.traces()).toEqual(["change", "failure"]);
    session.getState().signOut();
    expect(problems.traces()).toEqual([]);
  });

  it("keep another household's until it is open", async () => {
    const { problems, session, sent } = setup();
    session.getState().setHousehold("a");
    problems.capture("error", new Error("in a"));
    session.getState().signIn("hs_x");
    session.getState().setHousehold("b");
    await problems.flush();
    expect(sent).toHaveLength(0);
    session.getState().setHousehold("a");
    await problems.flush();
    expect(sent).toHaveLength(1);
  });
});

describe("frames", () => {
  it("drop the message and the server's address", () => {
    const chrome =
      "TypeError: Ana's list\n    at f (https://homy.example.ch:8443/assets/index-a1.js:2:345)\n    at https://homy.example.ch/assets/x.js?v=1:1:2";
    expect(frames(chrome)).toEqual(["at f (/assets/index-a1.js:2:345)", "at /assets/x.js:1:2"]);
    expect(frames("f@tauri://localhost/assets/x.js:1:2")).toEqual(["f@/assets/x.js:1:2"]);
  });
});
