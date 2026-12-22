import { admin, api } from "./tests/helpers";

/**
 * Open signup, household creation and connected storage for everyone, whatever a stopped run
 * left behind.
 */
export default async function globalSetup() {
  const token = await admin();
  const r = await api("PATCH", "/api/instance/settings", token, {
    signup: "open",
    household_creation: "anyone",
    external_storage: "owners",
    storage_private_networks: true,
  });
  if (r.status !== 200) throw new Error(`could not reset the installation: ${r.status}`);
}
