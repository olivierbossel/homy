/** The app's module icons and washes, as in `apps/homy/src/index.css` and each manifest. */
export const TILES = {
  today: { icon: "Sun", from: "0.93 0.07 80", to: "0.85 0.1 45" },
  inbox: { icon: "Inbox", from: "0.93 0.05 230", to: "0.83 0.08 270" },
  files: { icon: "FolderTree", from: "0.94 0.03 180", to: "0.84 0.06 195" },
  money: { icon: "Wallet", from: "0.94 0.06 130", to: "0.82 0.11 155" },
  documents: { icon: "FileText", from: "0.95 0.03 90", to: "0.85 0.05 70" },
  calendar: { icon: "CalendarDays", from: "0.93 0.05 280", to: "0.83 0.08 300" },
  contacts: { icon: "Users", from: "0.94 0.05 120", to: "0.85 0.08 140" },
  shopping: { icon: "ShoppingBasket", from: "0.94 0.07 100", to: "0.84 0.11 70" },
  todo: { icon: "SquareCheckBig", from: "0.94 0.05 250", to: "0.83 0.09 265" },
  photos: { icon: "Images", from: "0.94 0.05 20", to: "0.83 0.1 0" },
  chores: { icon: "ListChecks", from: "0.94 0.06 160", to: "0.84 0.09 180" },
  rewards: { icon: "Trophy", from: "0.95 0.06 75", to: "0.85 0.1 45" },
  assistant: { icon: "Sparkles", from: "0.93 0.07 60", to: "0.8 0.13 38" },
  spaces: { icon: "UsersRound", from: "0.93 0.04 200", to: "0.82 0.07 220" },
} as const;
export type TileId = keyof typeof TILES;
