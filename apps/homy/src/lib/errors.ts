import { ApiError } from "@homy/core";
import type { TFunction } from "i18next";

/** Server messages are already human readable; network failures get a translated message. */
export function errorMessage(err: unknown, t: TFunction): string {
  if (err instanceof ApiError) return err.message;
  if (err instanceof TypeError) return t("errors.offline");
  return t("errors.generic");
}
