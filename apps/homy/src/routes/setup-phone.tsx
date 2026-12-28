import { useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { AuthLayout } from "@/components/auth-layout";
import { Button } from "@/components/ui/button";
import { phoneOffer } from "@/lib/phone-offer";

/** The last step on a phone: its photos. Offered once, never needed. */
export function SetupPhonePage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  return (
    <AuthLayout title={t("setup.phoneTitle")} hint={t("setup.phoneHint")}>
      <div className="grid gap-3">
        <Button
          size="lg"
          className="h-11 rounded-full"
          onClick={() => {
            phoneOffer.done();
            void navigate({ to: "/settings/$section", params: { section: "devices" } });
          }}
        >
          {t("setup.phoneYes")}
        </Button>
        <Button variant="outline" size="lg" className="h-11 rounded-full" onClick={phoneOffer.done}>
          {t("setup.phoneNo")}
        </Button>
      </div>
    </AuthLayout>
  );
}
