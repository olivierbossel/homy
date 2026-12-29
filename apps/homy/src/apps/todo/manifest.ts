import { CircleCheckBig, ListPlus, SquareCheckBig } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { TodoPage } from "./page";
import { TodoPill } from "./today";

export const manifest: AppManifest = {
  id: "todo",
  spaces: "merged",
  path: "/todo",
  key: "k",
  icon: SquareCheckBig,
  Page: TodoPage,
  TodayPill: TodoPill,
  create: [
    { open: "task", label: "todo.newTask", icon: CircleCheckBig },
    { open: "new", label: "todo.newList", icon: ListPlus },
  ],
};
