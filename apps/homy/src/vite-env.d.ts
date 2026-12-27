/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** The app's version, from its package.json (vite.config.ts). */
  readonly VITE_APP_VERSION: string;
  /** Development: where the fake services listen (default http://127.0.0.1:8781). */
  readonly VITE_HOMY_DEV_FAKES?: string;
  /** Development: `off` hides the Dev button unless the browser turned it on (e2e). */
  readonly VITE_HOMY_DEV_TOOLS?: "on" | "off";
}
