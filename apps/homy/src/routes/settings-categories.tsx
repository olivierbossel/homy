import {
  type Category,
  categoryName,
  useCategories,
  useCategoryRules,
  useCreateCategory,
  useDeleteCategory,
  useDeleteCategoryRule,
  useUpdateCategory,
} from "@homy/core";
import { Plus, Trash2, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

const KINDS = ["expense", "income", "transfer"] as const;

export function CategorySettings() {
  const { t, i18n } = useTranslation();
  const categories = useCategories();
  const rules = useCategoryRules().data ?? [];
  const create = useCreateCategory();
  const deleteRule = useDeleteCategoryRule();
  const [name, setName] = useState("");
  const [kind, setKind] = useState<(typeof KINDS)[number]>("expense");
  const [deleting, setDeleting] = useState<Category | null>(null);
  const list = categories.data ?? [];
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <Section title={t("categories.title")} hint={t("categories.hint")}>
        {categories.isLoading ? (
          <Skeleton className="h-40 rounded-2xl" />
        ) : (
          <div className="grid gap-6">
            {KINDS.map((k) => (
              <div key={k}>
                <h3 className="mb-2 text-sm font-medium text-muted-foreground">
                  {t(`categories.groups.${k}`)}
                </h3>
                <ul className="grid gap-1.5 sm:grid-cols-2">
                  {list
                    .filter((c) => c.kind === k)
                    .sort((a, b) =>
                      categoryName(a, t).localeCompare(categoryName(b, t), i18n.language),
                    )
                    .map((c) => (
                      <CategoryItem key={c.id} category={c} onDelete={() => setDeleting(c)} />
                    ))}
                </ul>
              </div>
            ))}
            <form
              className="flex flex-wrap gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                if (!name.trim()) return;
                create.mutate({ name, kind }, { onSuccess: () => setName(""), onError });
              }}
            >
              <Input
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder={t("categories.namePlaceholder")}
                aria-label={t("categories.namePlaceholder")}
                className="h-11 min-w-48 flex-1 rounded-xl"
              />
              <Select value={kind} onValueChange={(v) => setKind(v as typeof kind)}>
                <SelectTrigger className="w-40" aria-label={t("accounts.kind")}>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {KINDS.map((k) => (
                    <SelectItem key={k} value={k}>
                      {t(`categories.groups.${k}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <Button type="submit" className="h-11 rounded-full px-5" disabled={create.isPending}>
                <Plus />
                {t("categories.add")}
              </Button>
            </form>
          </div>
        )}
      </Section>

      <Section title={t("categories.rules")} hint={t("categories.rulesHint")}>
        {rules.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t("categories.noRules")}</p>
        ) : (
          <ul className="divide-y divide-border/60">
            {rules.map((r) => {
              const c = list.find((x) => x.id === r.category_id);
              return (
                <li key={r.id} className="flex items-center gap-3 py-2">
                  <span className="min-w-0 flex-1 truncate font-mono text-sm">“{r.pattern}”</span>
                  <span className="text-sm text-muted-foreground">
                    → {c ? categoryName(c, t) : "—"}
                  </span>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-(--control-sm) rounded-full text-muted-foreground"
                    aria-label={t("invoices.delete")}
                    onClick={() => deleteRule.mutate(r.id, { onError })}
                  >
                    <X />
                  </Button>
                </li>
              );
            })}
          </ul>
        )}
      </Section>

      <DeleteCategoryDialog category={deleting} onClose={() => setDeleting(null)} />
    </div>
  );
}

function CategoryItem({ category, onDelete }: { category: Category; onDelete: () => void }) {
  const { t } = useTranslation();
  const update = useUpdateCategory();
  const display = categoryName(category, t);
  const [value, setValue] = useState(display);
  const save = () => {
    const v = value.trim();
    if (!v || v === display) return setValue(display);
    update.mutate(
      { id: category.id, name: v },
      {
        onError: (e) => {
          toast.error(errorMessage(e, t));
          setValue(display);
        },
      },
    );
  };
  return (
    <li className="flex items-center gap-1 rounded-xl bg-secondary/60 pr-1">
      <Input
        value={value}
        onChange={(e) => setValue(e.target.value)}
        onBlur={save}
        onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
        aria-label={display}
        className="h-(--control-sm) flex-1 border-transparent bg-transparent shadow-none"
      />
      <Button
        variant="ghost"
        size="icon"
        className="size-(--control-sm) shrink-0 rounded-full text-muted-foreground hover:text-destructive"
        aria-label={`${t("invoices.delete")}: ${display}`}
        onClick={onDelete}
      >
        <Trash2 />
      </Button>
    </li>
  );
}

function DeleteCategoryDialog({
  category,
  onClose,
}: {
  category: Category | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const del = useDeleteCategory();
  return (
    <Dialog open={!!category} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("invoices.delete")}</DialogTitle>
          <DialogDescription>
            {t("categories.deleteConfirm", { name: category ? categoryName(category, t) : "" })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("docs.cancel")}
          </Button>
          <Button
            variant="destructive"
            className="rounded-full"
            onClick={() =>
              category &&
              del.mutate(category.id, {
                onSuccess: onClose,
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {t("invoices.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
