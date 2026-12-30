import { Gift, Trophy } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { RewardsPage } from "./page";
import { RewardsPill } from "./today";

export const manifest: AppManifest = {
  id: "rewards",
  spaces: "none",
  path: "/rewards",
  key: "w",
  icon: Trophy,
  Page: RewardsPage,
  TodayPill: RewardsPill,
  create: [{ open: "new", label: "rewards.new", icon: Gift, managers: true }],
};
