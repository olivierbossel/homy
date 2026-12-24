import {
  type AppId,
  type SettingsContext,
  type SettingsGroup,
  useCurrentHousehold,
  useEnabledApps,
  useIsGuest,
  usePhoneBackupAvailable,
} from "@homy/core";
import {
  Activity,
  AppWindow,
  ArchiveRestore,
  BarChart3,
  Bot,
  HardDrive,
  Home,
  KeyRound,
  Link,
  Link2,
  type LucideIcon,
  MessageCircle,
  Newspaper,
  SlidersHorizontal,
  Smartphone,
  Tags,
  Users,
  UsersRound,
} from "lucide-react";
import { type ComponentType, useMemo } from "react";
import { allApps, appManifests } from "@/apps";
import { DigestSettings, PreferencesSettings, UsageSettings } from "./settings-account";
import { ActivitySettings } from "./settings-activity";
import { AiSettingsPanel } from "./settings-ai";
import { AppSettings } from "./settings-apps";
import { CategorySettings } from "./settings-categories";
import { ChannelSetup, MessagingSettings } from "./settings-channels";
import { ConnectionsSettings } from "./settings-connections";
import { DataSettings } from "./settings-data";
import { DeviceSettings } from "./settings-devices";
import { HouseholdGeneral, MembersSettings } from "./settings-household";
import { LinksSettings } from "./settings-links";
import { SpacesSettings } from "./settings-spaces";
import { StorageSettings } from "./settings-storage";
import { TokenSettings } from "./settings-tokens";

/** A core section: its label (i18n key), its icon, and what it shows. */
export interface CoreSection {
  label: string;
  icon: LucideIcon;
  Component: ComponentType;
}

export const YOU: Record<string, CoreSection> = {
  preferences: {
    label: "settings.preferences",
    icon: SlidersHorizontal,
    Component: PreferencesSettings,
  },
  digest: { label: "settings.digest", icon: Newspaper, Component: DigestSettings },
  usage: { label: "settings.usage", icon: BarChart3, Component: UsageSettings },
  connections: { label: "settings.connections", icon: Link2, Component: ConnectionsSettings },
  messaging: { label: "settings.messaging", icon: MessageCircle, Component: MessagingSettings },
  spaces: { label: "settings.spaces", icon: UsersRound, Component: SpacesSettings },
  data: { label: "settings.data", icon: ArchiveRestore, Component: DataSettings },
  links: { label: "settings.links", icon: Link, Component: LinksSettings },
  devices: { label: "settings.devices", icon: Smartphone, Component: DeviceSettings },
  tokens: { label: "settings.tokens", icon: KeyRound, Component: TokenSettings },
};

export const HOUSEHOLD: Record<string, CoreSection> = {
  general: { label: "settings.general", icon: Home, Component: HouseholdGeneral },
  members: { label: "settings.members", icon: Users, Component: MembersSettings },
  apps: { label: "settings.apps", icon: AppWindow, Component: AppSettings },
  channels: { label: "settings.channels", icon: MessageCircle, Component: ChannelSetup },
  ai: { label: "settings.ai", icon: Bot, Component: AiSettingsPanel },
  categories: { label: "settings.categories", icon: Tags, Component: CategorySettings },
  storage: { label: "settings.storageTab", icon: HardDrive, Component: StorageSettings },
  activity: { label: "settings.activity", icon: Activity, Component: ActivitySettings },
};

export const CORE: Record<SettingsGroup, Record<string, CoreSection>> = {
  you: YOU,
  household: HOUSEHOLD,
};

const withPreferences = allApps.filter((a) => a.preferences).map((a) => a.id);
const withSettings = allApps.filter((a) => a.settings).map((a) => a.id);

/** What decides which sections the current member sees. */
export function useSettingsContext(): SettingsContext {
  const role = useCurrentHousehold()?.role;
  const apps = useEnabledApps();
  const phoneBackup = usePhoneBackupAvailable();
  const guest = useIsGuest();
  return useMemo(
    () => ({
      role,
      apps,
      phoneBackup,
      guest,
      appsWithPreferences: withPreferences,
      appsWithSettings: withSettings,
    }),
    [role, apps, phoneBackup, guest],
  );
}

/** The app a section id names, if it names one. */
export const sectionApp = (section: string) =>
  section in appManifests ? appManifests[section as AppId] : undefined;
