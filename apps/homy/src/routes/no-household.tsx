import { useLogout, useMe } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { Home, KeyRound, LogOut, Plus, ServerCog } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { CreateHouseholdDialog, JoinHouseholdDialog } from "@/components/household-dialogs";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";

/** A signed-in user in no household (they left, or theirs was deleted): create or join one. */
export function NoHouseholdPage() {
  const { t } = useTranslation();
  const me = useMe().data;
  const logout = useLogout();
  const [dialog, setDialog] = useState<"new" | "join" | null>(null);
  const canCreate = me?.can_create_households ?? false;
  return (
    <main className="grid min-h-dvh place-items-center p-6">
      <div className="panel grid w-full max-w-md gap-6 p-8 text-center">
        <div className="mx-auto">
          <Logo />
        </div>
        <span className="tile mx-auto size-12" style={{ background: "var(--tile-documents)" }}>
          <Home className="size-5" />
        </span>
        <div className="grid gap-2">
          <h1 className="text-2xl font-light tracking-tight text-balance">
            {t("households.noneTitle")}
          </h1>
          <p className="text-muted-foreground text-pretty">
            {canCreate ? t("households.noneHint") : t("households.noneNoCreate")}
          </p>
        </div>
        <div className="grid gap-2 sm:flex sm:justify-center">
          {canCreate && (
            <Button className="h-11 rounded-full px-5" onClick={() => setDialog("new")}>
              <Plus /> {t("households.newTitle")}
            </Button>
          )}
          <Button
            variant={canCreate ? "outline" : "default"}
            className="h-11 rounded-full px-5"
            onClick={() => setDialog("join")}
          >
            <KeyRound /> {t("households.joinTitle")}
          </Button>
        </div>
        <div className="flex flex-wrap justify-center gap-1">
          {me?.is_admin && (
            <Button variant="ghost" className="rounded-full text-muted-foreground" asChild>
              <Link to="/admin">
                <ServerCog /> {t("admin.entry")}
              </Link>
            </Button>
          )}
          <Button
            variant="ghost"
            className="rounded-full text-muted-foreground"
            onClick={() => logout.mutate()}
          >
            <LogOut /> {t("auth.signOut")}
          </Button>
        </div>
      </div>
      {dialog === "new" && <CreateHouseholdDialog onClose={() => setDialog(null)} />}
      {dialog === "join" && <JoinHouseholdDialog onClose={() => setDialog(null)} />}
    </main>
  );
}
