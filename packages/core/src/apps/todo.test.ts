import { describe, expect, it } from "vitest";
import {
  dueCount,
  groupTodos,
  isOverdue,
  readTask,
  stepBefore,
  type TodoTask,
  taskLines,
  todoGroup,
} from "./todo";

/** Wednesday 30 December 2026, 10:00. */
const NOW = new Date(2026, 11, 30, 10, 0);
const task = (title: string, due_date: string | null, due_time: string | null = null) =>
  ({ id: title, title, due_date, due_time, priority: null, completed_at: null }) as TodoTask;

describe("my tasks", () => {
  it("puts each task in its group", () => {
    const group = (d: string | null, h?: string) => todoGroup(task("x", d, h ?? null), NOW);
    expect(group(null)).toBe("someday");
    expect(group("2026-12-29")).toBe("overdue");
    expect(group("2026-12-30")).toBe("today");
    expect(group("2026-12-30", "09:59:00")).toBe("overdue");
    expect(group("2026-12-30", "10:00:00")).toBe("today");
    expect(group("2027-01-03")).toBe("week");
    expect(group("2027-01-04")).toBe("later");
  });
  it("keeps tomorrow in the week on a Sunday", () => {
    const sunday = new Date(2027, 0, 3, 23, 30);
    expect(todoGroup(task("x", "2027-01-04"), sunday)).toBe("week");
    expect(todoGroup(task("x", "2027-01-05"), sunday)).toBe("later");
  });
  it("starts with the highest priority, then the first due", () => {
    const urgent = { ...task("urgent", "2026-12-28"), priority: "high" as const };
    const all = [task("b", "2026-12-29"), task("a", "2026-12-01"), urgent, task("c", null)];
    expect(groupTodos(all, NOW).map((g) => [g.group, g.tasks.map((t) => t.id)])).toEqual([
      ["overdue", ["urgent", "a", "b"]],
      ["someday", ["c"]],
    ]);
    expect(dueCount([...all, task("d", "2026-12-30"), task("e", "2026-12-31")], NOW)).toBe(4);
  });
  it("is never late once done", () => {
    expect(isOverdue({ ...task("x", "2020-01-01"), completed_at: "2026-01-01" }, NOW)).toBe(false);
  });
});

describe("adding", () => {
  it("reads one task a line", () => {
    expect(taskLines("- Milk\n\n* [ ] Bread\r\n[x] Eggs\n  3 lamps ")).toEqual([
      "Milk",
      "Bread",
      "Eggs",
      "3 lamps",
    ]);
  });
  it("gives the server a day and a time", () => {
    expect(readTask("Dentist tomorrow 9:05", NOW)).toEqual({
      title: "Dentist",
      due_date: "2026-12-31",
      due_time: "09:05:00",
    });
    expect(readTask("Dentist", NOW)).toEqual({ title: "Dentist", due_date: null, due_time: null });
  });
});

describe("one step up or down", () => {
  const order = [{ id: "a" }, { id: "b" }, { id: "c" }];
  it("goes in front of another, or last", () => {
    expect(stepBefore(order, "b", -1)).toBe("a");
    expect(stepBefore(order, "a", 1)).toBe("c");
    expect(stepBefore(order, "b", 1)).toBeNull();
    expect(stepBefore(order, "a", -1)).toBeUndefined();
    expect(stepBefore(order, "c", 1)).toBeUndefined();
    expect(stepBefore(order, "gone", 1)).toBeUndefined();
  });
});
