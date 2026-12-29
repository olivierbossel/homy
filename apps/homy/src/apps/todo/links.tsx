import {
  type TodoShareLink,
  todoShareUrl,
  type UpdateTodoShare,
  useTodoShareOps,
  useTodoShares,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { Check, Link2, SquareCheckBig } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { EmailPanel } from "@/components/share/email";
import {
  LinkFields,
  LinkOption,
  LinkRow,
  linkFields,
  linkSettings,
  useCopyAddress,
  useLinkOrigin,
} from "@/components/share/fields";
import type { SharedLink } from "@/components/share/sources";
import type { AnyLink, LinkedTodo } from "@/components/share/store";
import { Button } from "@/components/ui/button";
import { errorMessage } from "@/lib/errors";

/** As the lists of links show it: there is no download to forbid. */
const asLink = (l: TodoShareLink): AnyLink => ({ ...l, allow_download: true });

function useAbout() {
  const { t } = useTranslation();
  return (l: TodoShareLink) => [
    l.name !== l.list && l.list,
    l.include_details && t("todo.links.withDetails"),
  ];
}

/** Say that a link changed, or that a guardian has to look at it again. */
function useChanged() {
  const { t } = useTranslation();
  return (l: TodoShareLink) =>
    toast.success(t(l.status === "pending" ? "shares.pendingHint" : "shares.changed"));
}

/** In the Share window: a list by link, and the links it already has. */
export function ShareTodoPanel({
  item,
  onEmail,
}: {
  item: LinkedTodo;
  onEmail?: (id: string) => void;
}) {
  const { t } = useTranslation();
  const ops = useTodoShareOps();
  const copy = useCopyAddress();
  const origin = useLinkOrigin();
  const about = useAbout();
  const changed = useChanged();
  const [made, setMade] = useState<string | null>(null);
  const [editing, setEditing] = useState<TodoShareLink | null>(null);
  const live = (useTodoShares().data ?? []).filter(
    (l) => l.list_id === item.id && l.status !== "revoked",
  );
  const stop = async (l: TodoShareLink) => {
    try {
      await ops.revoke(l.id);
      if (editing?.id === l.id) setEditing(null);
      toast.success(t("shares.revoked"));
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };
  return (
    <>
      <p className="text-sm text-muted-foreground">{t("todo.links.hint")}</p>
      <LinkForm
        // Another link is another form.
        key={editing?.id ?? `new-${made}`}
        name={item.name}
        editable={item.editable}
        link={editing}
        onCancel={() => setEditing(null)}
        onSave={async (settings) => {
          if (editing) {
            const link = await ops.update(editing.id, settings);
            setEditing(null);
            changed(link);
            return;
          }
          const link = await ops.create({ list_id: item.id, ...settings });
          setMade(link.id);
          if (link.status === "active") await copy(todoShareUrl(link, origin));
        }}
      />
      {live.length > 0 && (
        <section aria-label={t("shares.existing")} className="grid gap-2">
          <h3 className="text-sm font-medium">{t("shares.existing")}</h3>
          <ul className="grid gap-2" data-testid="todo-links">
            {live.map((l) => (
              <LinkRow
                key={l.id}
                link={asLink(l)}
                address={todoShareUrl(l, origin)}
                made={made === l.id}
                about={about(l)}
                onEmail={onEmail && (() => onEmail(l.id))}
                editing={editing?.id === l.id}
                onEdit={() => setEditing(editing?.id === l.id ? null : l)}
                onStop={() => void stop(l)}
              />
            ))}
          </ul>
          {live.some((l) => l.status === "pending") && (
            <p className="text-xs text-muted-foreground">{t("shares.pendingHint")}</p>
          )}
          {live.some((l) => !l.url) && (
            <p className="text-xs text-muted-foreground">{t("shares.localHint")}</p>
          )}
        </section>
      )}
    </>
  );
}

/** In the Share window: a link to the list by email, or a new one that only shows. */
export function ShareTodoEmail({
  item,
  first,
  onSent,
}: {
  item: LinkedTodo;
  first?: string;
  onSent: () => void;
}) {
  const ops = useTodoShareOps();
  const links = useTodoShares();
  if (!links.data) return null;
  return (
    <EmailPanel
      kind="todo"
      links={links.data.filter((l) => l.list_id === item.id).map(asLink)}
      first={first}
      create={() => ops.create({ list_id: item.id })}
      onSent={onSent}
    />
  );
}

function EditTodoLink({ link, onDone }: { link: TodoShareLink; onDone: () => void }) {
  const { update } = useTodoShareOps();
  const changed = useChanged();
  return (
    <LinkForm
      name={link.list}
      // The server says no to a list its creator can't change.
      editable
      link={link}
      onCancel={onDone}
      onSave={async (settings) => {
        changed(await update(link.id, settings));
        onDone();
      }}
    />
  );
}

/** The settings of a new link, or of `link`, whose address stays the same. */
function LinkForm({
  name,
  editable,
  link,
  onSave,
  onCancel,
}: {
  name: string;
  editable: boolean;
  link: TodoShareLink | null;
  onSave: (settings: UpdateTodoShare) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const [fields, setFields] = useState(() =>
    linkFields(link && asLink(link), link && link.name !== link.list ? link.name : ""),
  );
  const [details, setDetails] = useState(link?.include_details ?? false);
  const [edit, setEdit] = useState(link?.allow_edit ?? false);
  const [busy, setBusy] = useState(false);
  const save = async () => {
    setBusy(true);
    try {
      await onSave({
        ...linkSettings(fields),
        include_details: details,
        ...(editable && { allow_edit: edit }),
      });
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };
  return (
    <form
      className="grid grid-cols-[minmax(0,1fr)] gap-4"
      aria-label={link ? t("shares.changeTitle") : t("shares.create")}
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <LinkFields
        value={fields}
        onChange={setFields}
        link={link && asLink(link)}
        placeholder={name}
      />
      <LinkOption
        label={t("todo.links.details")}
        hint={t("todo.links.detailsHint")}
        checked={details}
        onChange={setDetails}
      />
      {editable && (
        <LinkOption
          label={t("todo.links.edit")}
          hint={t("todo.links.editHint")}
          checked={edit}
          onChange={setEdit}
        />
      )}
      <div className="flex gap-2">
        {link && (
          <Button type="button" variant="outline" className="flex-1" onClick={onCancel}>
            {t("shares.cancel")}
          </Button>
        )}
        <Button type="submit" className="flex-1" disabled={busy}>
          {link ? <Check /> : <Link2 />}
          {link ? t("shares.save") : t("shares.create")}
        </Button>
      </div>
    </form>
  );
}

/** The member's links to lists, on the page of everything they share. */
export function useTodoLinks(everyone: boolean): SharedLink[] | undefined {
  const { t } = useTranslation();
  const query = useTodoShares(everyone);
  const ops = useTodoShareOps();
  const origin = useLinkOrigin();
  const about = useAbout();
  const navigate = useNavigate();
  if (query.isLoading) return undefined;
  return (query.data ?? []).map((l) => ({
    kind: "todo",
    type: "todo_list",
    link: asLink(l),
    address: todoShareUrl(l, origin),
    about: about(l),
    place: !!l.list_id && {
      label: t("shares.showInTodo"),
      icon: SquareCheckBig,
      onSelect: () => void navigate({ to: "/todo", search: { list: l.list_id } as never }),
    },
    edit: (done) => <EditTodoLink link={l} onDone={done} />,
    stop: () => ops.revoke(l.id),
    forget: () => ops.forget(l.id),
    decide: ops.decide,
  }));
}
