import {
  type ExternalApp,
  useAllowExternal,
  useExternalApps,
  useExternalMembers,
  useExternalUsage,
  useInstallExternal,
  useIsGuest,
  useMe,
  useRemoveExternal,
  useSetExternal,
  useSetExternalMember,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { MemberPicture } from "@/components/person";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label, Legend } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { Section } from "@/routes/settings-ui";
import { externalIcon, words } from ".";
import { Permissions } from "./permissions";

/** The apps that aren't part of Homy: the owner adds them, each member answers for their data. */
export function ExternalApps({ owner }: { owner: boolean }) {
  const { t, i18n } = useTranslation();
  const guest = useIsGuest();
  const { data = [] } = useExternalApps();
  const [open, setOpen] = useState<string | null>(null);
  const shown = data.find((a) => a.manifest.id === open);
  if (guest || data.length === 0) return null;
  return (
    <Section title={t("external.title")} hint={t("external.hint")}>
      <ul className="grid gap-1">
        {data.map((a) => {
          const { id, name, description } = a.manifest;
          const Icon = externalIcon(a);
          return (
            <li key={id} className="flex flex-wrap items-center gap-4 py-2">
              <span className="tile size-10 shrink-0" style={tileStyle(id)}>
                <Icon className="size-[1.125rem]" strokeWidth={1.75} />
              </span>
              <span className="min-w-40 flex-1">
                <span className="flex flex-wrap items-center gap-2 font-medium">
                  {words(name, i18n.language)}
                  {owner && a.installed && a.wants.length > 0 && (
                    <Badge variant="secondary">{t("external.asksMore")}</Badge>
                  )}
                </span>
                <span className="block text-sm text-muted-foreground">
                  {a.installed && !a.enabled
                    ? t("external.turnedOff")
                    : words(description, i18n.language)}
                </span>
              </span>
              <Button
                variant="outline"
                size="sm"
                aria-label={`${t(a.installed ? "external.manage" : "external.add")} ${words(name, i18n.language)}`}
                onClick={() => setOpen(id)}
              >
                {t(a.installed ? "external.manage" : "external.add")}
              </Button>
            </li>
          );
        })}
      </ul>
      <Dialog open={!!shown} onOpenChange={(o) => !o && setOpen(null)}>
        <DialogContent size="md">
          {shown &&
            (shown.installed ? (
              <Manage app={shown} owner={owner} onClose={() => setOpen(null)} />
            ) : (
              <Install app={shown} onClose={() => setOpen(null)} />
            ))}
        </DialogContent>
      </Dialog>
    </Section>
  );
}

function useFailed() {
  const { t } = useTranslation();
  return { onError: (e: Error) => void toast.error(errorMessage(e, t)) };
}

function Install({ app, onClose }: { app: ExternalApp; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const install = useInstallExternal();
  const failed = useFailed();
  const { id, name, description, permissions = [] } = app.manifest;
  return (
    <>
      <DialogHeader>
        <DialogTitle>
          {t("external.install.title", { app: words(name, i18n.language) })}
        </DialogTitle>
        <DialogDescription>{words(description, i18n.language)}</DialogDescription>
      </DialogHeader>
      <DialogBody className="grid gap-4">
        {permissions.length > 0 && <p>{t("external.install.asks")}</p>}
        <Permissions of={permissions} />
        <p className="text-sm text-muted-foreground">{t("external.install.own")}</p>
      </DialogBody>
      <DialogFooter>
        <Button variant="ghost" onClick={onClose}>
          {t("households.cancel")}
        </Button>
        <Button
          disabled={install.isPending}
          onClick={() =>
            install.mutate({ app: id, permissions }, { ...failed, onSuccess: onClose })
          }
        >
          {t("external.install.confirm")}
        </Button>
      </DialogFooter>
    </>
  );
}

function Choice({
  id,
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  id: string;
  label: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <div className="flex items-center gap-4">
      <div className="min-w-0 flex-1">
        <Label variant="choice" htmlFor={id}>
          {label}
        </Label>
        {hint && <p className="text-sm text-muted-foreground">{hint}</p>}
      </div>
      <Switch id={id} checked={checked} disabled={disabled} onCheckedChange={onChange} />
    </div>
  );
}

/** Everything about an app that is there: the owner's controls, and each member's own answer. */
export function Manage({
  app,
  owner,
  onClose,
}: {
  app: ExternalApp;
  owner: boolean;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const me = useMe().data;
  const { id, permissions = [] } = app.manifest;
  const name = words(app.manifest.name, i18n.language);
  const members = useExternalMembers(id, owner).data ?? [];
  const set = useSetExternal();
  const setMember = useSetExternalMember();
  const allow = useAllowExternal();
  const install = useInstallExternal();
  const failed = useFailed();
  const [removing, setRemoving] = useState(false);
  if (removing)
    return <Remove app={id} name={name} onBack={() => setRemoving(false)} onDone={onClose} />;
  const answer = (userId: string, yes: boolean) =>
    allow.mutate({ app: id, userId, permissions: yes ? app.granted : [] }, failed);
  // The owner answers for a child.
  const child = me?.policy?.profile === "child";
  return (
    <>
      <DialogHeader>
        <DialogTitle>{name}</DialogTitle>
        <DialogDescription>{words(app.manifest.description, i18n.language)}</DialogDescription>
      </DialogHeader>
      <DialogBody className="grid gap-6">
        {owner && app.wants.length > 0 && (
          <div className="grid justify-items-start gap-3">
            <p>{t("external.install.more")}</p>
            <Permissions of={app.wants} />
            <Button
              size="sm"
              disabled={install.isPending}
              onClick={() => install.mutate({ app: id, permissions }, failed)}
            >
              {t("external.install.grant")}
            </Button>
          </div>
        )}
        <Permissions of={app.granted} />
        {me && !child && app.mine && app.granted.length > 0 && (
          <Choice
            id="external-mine"
            label={t("external.mine")}
            checked={!!app.allowed?.length}
            disabled={allow.isPending}
            onChange={(yes) => answer(me.user.id, yes)}
          />
        )}
        {owner && (
          <Choice
            id="external-on"
            label={t("external.enabled")}
            hint={t("external.enabledHint")}
            checked={app.enabled}
            disabled={set.isPending}
            onChange={(enabled) => set.mutate({ app: id, enabled }, failed)}
          />
        )}
        {owner && app.enabled && members.length > 0 && (
          <fieldset className="grid gap-3">
            <Legend>{t("external.members")}</Legend>
            {members.map((m) => (
              <div key={m.user_id} className="grid gap-3">
                <div className="flex items-center gap-3">
                  <MemberPicture userId={m.user_id} name={m.name} />
                  <div className="flex-1">
                    <Choice
                      id={`external-member-${m.user_id}`}
                      label={m.name}
                      checked={m.enabled}
                      disabled={setMember.isPending}
                      onChange={(enabled) =>
                        setMember.mutate({ app: id, userId: m.user_id, enabled }, failed)
                      }
                    />
                  </div>
                </div>
                {m.enabled && m.child_allows != null && app.granted.length > 0 && (
                  <Choice
                    id={`external-child-${m.user_id}`}
                    label={t("external.childAllows", { name: m.name })}
                    checked={m.child_allows}
                    disabled={allow.isPending}
                    onChange={(yes) => answer(m.user_id, yes)}
                  />
                )}
              </div>
            ))}
          </fieldset>
        )}
      </DialogBody>
      {owner && (
        <DialogFooter>
          <Button variant="destructive-ghost" onClick={() => setRemoving(true)}>
            {t("external.remove")}
          </Button>
        </DialogFooter>
      )}
    </>
  );
}

function Remove({
  app,
  name,
  onBack,
  onDone,
}: {
  app: string;
  name: string;
  onBack: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const usage = useExternalUsage(app, true);
  const remove = useRemoveExternal();
  const failed = useFailed();
  return (
    <>
      <DialogHeader>
        <DialogTitle>{t("external.removing.title", { app: name })}</DialogTitle>
        <DialogDescription>
          {usage.data && t("external.removing.body", { count: usage.data.records })}
        </DialogDescription>
      </DialogHeader>
      {!!usage.data?.records && (
        <DialogBody>
          <Link
            to="/settings/$section"
            params={{ section: "data" }}
            className="text-primary underline-offset-4 hover:underline"
          >
            {t("external.removing.export")}
          </Link>
        </DialogBody>
      )}
      <DialogFooter>
        <Button variant="ghost" onClick={onBack}>
          {t("households.cancel")}
        </Button>
        <Button
          variant="destructive"
          // Never before the member can read what goes with it.
          disabled={!usage.data || remove.isPending}
          onClick={() => remove.mutate(app, { ...failed, onSuccess: onDone })}
        >
          {t("external.removing.confirm")}
        </Button>
      </DialogFooter>
    </>
  );
}
