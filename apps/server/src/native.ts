import { invoke } from "@tauri-apps/api/core";

/** The server's options (`src-tauri/src/options.rs`). */
export interface Options {
  data_dir: string;
  port: number;
  /** `network`, `computer` (only this one), or an address someone wrote in the file. */
  listen: string;
  /** What the apps call it; empty: the computer's name. */
  name: string;
  discovery: boolean;
  tunnel: boolean;
}

export interface Setup {
  /** Null: nothing was chosen yet, the first steps come. */
  options: Options | null;
  /** The settings file can't be read. */
  error: string | null;
  default_data_dir: string;
  config: string;
}

/** The server (`src-tauri/src/server.rs`). */
export interface Status {
  phase: "stopped" | "starting" | "running" | "stopping" | "restarting" | "failed";
  version: string | null;
  name: string | null;
  port: number | null;
  addresses: string[];
  first_run: boolean;
  tunnel: { running: boolean; ticket: string | null; connected: boolean; error: string | null };
  /** Why it failed: a word, and what the server said. */
  reason: string | null;
  message: string | null;
  /** When it starts again by itself after a crash, in milliseconds since 1970. */
  restart_at: number | null;
  backing_up: boolean;
}

/** What the app keeps for itself (`src-tauri/src/settings.rs`). */
export interface Settings {
  /** Null: in the data folder. */
  backup_folder: string | null;
  auto_update: boolean;
}

export interface Backup {
  file: string;
  /** `before_update`: the data without the files. */
  kind: "whole" | "before_update";
  bytes: number;
  created_at: string;
  version: string | null;
}

export interface Backups {
  folder: string;
  usual: boolean;
  /** Its disk isn't connected. */
  missing: boolean;
  same_disk: boolean;
  /** Newest first. */
  list: Backup[];
}

/** `src-tauri/src/updater.rs`. */
export interface Update {
  /** This build can look for updates. */
  on: boolean;
  current: string;
  version: string | null;
  /** The app can replace itself; a `.deb` is the system's to install. */
  in_place: boolean;
  installing: boolean;
  error: string | null;
}

export interface Folder {
  homy: boolean;
  occupied: boolean;
  writable: boolean;
  free_bytes: number | null;
}

export type News =
  ({ kind: "status" } & Status) | { kind: "backup"; file: string; error: string | null };

export interface Native {
  setup(): Promise<Setup>;
  status(): Promise<Status>;
  logs(): Promise<string[]>;
  openLogs(): Promise<void>;
  settings(): Promise<Settings>;
  setSettings(settings: Settings): Promise<void>;
  backups(): Promise<Backups>;
  checkBackup(file: string): Promise<void>;
  deleteBackup(file: string): Promise<void>;
  /** In the folder of backups. Its end comes as news. */
  backUpNow(name: string): Promise<void>;
  updateState(): Promise<Update>;
  checkUpdate(): Promise<Update>;
  /** The app closes and opens again, unless it fails. */
  installUpdate(): Promise<void>;
  onUpdate(hear: (update: Update) => void): () => void;
  inspectFolder(path: string): Promise<Folder>;
  checkPort(port: number): Promise<{ free: boolean; next: number | null }>;
  /** Writes the options and starts the server with them. */
  save(options: Options): Promise<void>;
  start(): Promise<void>;
  stop(): Promise<void>;
  restart(): Promise<void>;
  setTunnel(on: boolean): Promise<void>;
  /** Starts it: its end comes as news. */
  backup(file: string): Promise<void>;
  restore(file: string): Promise<void>;
  trayWords(words: Record<string, string>): Promise<void>;
  onNews(hear: (news: News) => void): () => void;
  /** The system's dialogs: null when closed without choosing. */
  pickFolder(from: string): Promise<string | null>;
  pickBackup(): Promise<string | null>;
  pickBackupTarget(name: string): Promise<string | null>;
  /** Whether the app opens with the computer. */
  opensAtLogin(): Promise<boolean>;
  setOpensAtLogin(on: boolean): Promise<void>;
  open(url: string): Promise<void>;
  /** The server's own answer: whether it still waits for its first account. */
  firstRun(port: number): Promise<boolean>;
}

declare global {
  interface Window {
    /** Stands in for the native side, for tests in a browser (e2e/tests/server-app.spec.ts). */
    __HOMY_FAKE_SERVER_APP__?: Native;
  }
}

const archive = [{ name: "Homy", extensions: ["gz", "dump"] }];

function listen<T>(event: string, hear: (payload: T) => void) {
  const stop = import("@tauri-apps/api/event").then((m) =>
    m.listen<T>(event, (e) => hear(e.payload)),
  );
  return () => void stop.then((f) => f());
}

const tauri: Native = {
  setup: () => invoke("setup"),
  status: () => invoke("status"),
  logs: () => invoke("logs"),
  openLogs: () => invoke("open_logs"),
  settings: () => invoke("settings"),
  setSettings: (settings) => invoke("set_settings", { settings }),
  backups: () => invoke("backups"),
  checkBackup: (file) => invoke("check_backup", { file }),
  deleteBackup: (file) => invoke("delete_backup", { file }),
  backUpNow: (name) => invoke("back_up_now", { name }),
  updateState: () => invoke("update_state"),
  checkUpdate: () => invoke("check_update"),
  installUpdate: () => invoke("install_update"),
  onUpdate: (hear) => listen("update", hear),
  inspectFolder: (path) => invoke("inspect_folder", { path }),
  checkPort: (port) => invoke("check_port", { port }),
  save: (options) => invoke("save", { options }),
  start: () => invoke("start"),
  stop: () => invoke("stop"),
  restart: () => invoke("restart"),
  setTunnel: (on) => invoke("set_tunnel", { on }),
  backup: (file) => invoke("backup", { file }),
  restore: (file) => invoke("restore", { file }),
  trayWords: (words) => invoke("tray_words", { words }),
  onNews: (hear) => listen("news", hear),
  async pickFolder(defaultPath) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    return open({ directory: true, canCreateDirectories: true, defaultPath });
  },
  async pickBackup() {
    const { open } = await import("@tauri-apps/plugin-dialog");
    return open({ filters: archive });
  },
  async pickBackupTarget(defaultPath) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    return save({ defaultPath, filters: archive });
  },
  opensAtLogin: async () => (await import("@tauri-apps/plugin-autostart")).isEnabled(),
  async setOpensAtLogin(on) {
    const m = await import("@tauri-apps/plugin-autostart");
    await (on ? m.enable() : m.disable());
  },
  open: async (url) => (await import("@tauri-apps/plugin-opener")).openUrl(url),
  async firstRun(port) {
    const answer = await fetch(`http://localhost:${port}/api/health`);
    return ((await answer.json()) as { first_run: boolean }).first_run;
  },
};

export const native: Native = window.__HOMY_FAKE_SERVER_APP__ ?? tauri;
