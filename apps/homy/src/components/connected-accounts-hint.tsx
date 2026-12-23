import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";

/** Points the Email and Calendar pages to Settings → Connected accounts. */
export function ConnectedAccountsHint() {
  const { t } = useTranslation();
  return (
    <p className="text-sm text-muted-foreground">
      {t("connections.moreServices")}{" "}
      <Link
        to="/settings/$section"
        params={{ section: "connections" }}
        className="text-primary underline-offset-4 hover:underline"
      >
        {t("connections.moreServicesLink")}
      </Link>
    </p>
  );
}
