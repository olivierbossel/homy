import {
  useDecideVisitorPhotos,
  useVisitorPhotoImage,
  useVisitorPhotos,
  type VisitorPhoto,
} from "@homy/core";
import { Check, Film, ImageIcon, Images, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu } from "@/components/item-menu";
import { PhotoPicture } from "@/components/photo-picture";
import { TodayPanel } from "@/components/today-panel";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { errorMessage } from "@/lib/errors";

/** How many show before "Show all". */
const FIRST = 6;

/** In an album: what visitors sent to it through a link, to accept or decline. */
export function VisitorPhotosPanel({ albumId }: { albumId: string }) {
  const { t } = useTranslation();
  const items = useVisitorPhotos(albumId).data ?? [];
  if (!items.length) return null;
  return (
    <section
      aria-labelledby="visitor-photos"
      className="panel grid gap-4 p-(--panel-pad)"
      data-testid="visitor-photos"
    >
      <div>
        <h2 id="visitor-photos" className="font-medium">
          {t("visitors.title")}
        </h2>
        <p className="mt-1 text-sm text-muted-foreground">{t("visitors.hint")}</p>
      </div>
      <Waiting key={albumId} items={items} />
    </section>
  );
}

/** On Today, for who can edit the albums: everything visitors sent. */
export function VisitorPhotosToday() {
  const { t } = useTranslation();
  const items = useVisitorPhotos().data ?? [];
  if (!items.length) return null;
  return (
    <TodayPanel id="photos" icon={<Images />} title={t("visitors.title")} to="/photos">
      <p className="mb-4 text-sm text-muted-foreground">{t("visitors.hint")}</p>
      <Waiting items={items} albums />
    </TodayPanel>
  );
}

function Waiting({ items, albums = false }: { items: VisitorPhoto[]; albums?: boolean }) {
  const { t } = useTranslation();
  const decide = useDecideVisitorPhotos();
  const [all, setAll] = useState(false);
  const [declining, setDeclining] = useState<string[] | null>(null);
  const run = (ids: string[], accept: boolean) =>
    decide.mutate(
      { ids, accept },
      {
        onSuccess: ({ count }) => {
          toast.success(t(accept ? "visitors.accepted" : "visitors.declined", { count }));
          setDeclining(null);
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  const ids = items.map((p) => p.id);
  return (
    <div className="grid gap-4">
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(9.5rem,1fr))] gap-3">
        {(all ? items : items.slice(0, FIRST)).map((p) => (
          <ItemMenu
            key={p.id}
            actions={[
              { label: t("visitors.accept"), icon: Check, onSelect: () => run([p.id], true) },
              {
                label: t("visitors.decline"),
                icon: X,
                destructive: true,
                separated: true,
                onSelect: () => setDeclining([p.id]),
              },
            ]}
          >
            <li className="grid content-start gap-2">
              <Picture photo={p} />
              <span className="min-w-0 px-1 text-xs text-muted-foreground">
                <span className="block truncate text-sm text-foreground">
                  {p.visitor_name
                    ? t("visitors.from", { name: p.visitor_name })
                    : t("visitors.unnamed")}
                </span>
                {albums && <span className="block truncate">{p.album_name}</span>}
              </span>
              <span className="flex gap-1.5">
                <Button
                  size="sm"
                  className="flex-1"
                  disabled={decide.isPending}
                  aria-label={t("visitors.acceptName", { name: p.filename })}
                  onClick={() => run([p.id], true)}
                >
                  {t("visitors.accept")}
                </Button>
                <Button
                  size="icon-sm"
                  variant="destructive"
                  disabled={decide.isPending}
                  aria-label={t("visitors.declineName", { name: p.filename })}
                  onClick={() => setDeclining([p.id])}
                >
                  <X />
                </Button>
              </span>
            </li>
          </ItemMenu>
        ))}
      </ul>
      {items.length > 1 && (
        <div className="flex flex-wrap gap-2">
          <Button size="sm" disabled={decide.isPending} onClick={() => run(ids, true)}>
            <Check />
            {t("visitors.acceptAll")}
          </Button>
          <Button
            size="sm"
            variant="destructive"
            disabled={decide.isPending}
            onClick={() => setDeclining(ids)}
          >
            <X />
            {t("visitors.declineAll")}
          </Button>
          {!all && items.length > FIRST && (
            <Button size="sm" variant="ghost" onClick={() => setAll(true)}>
              {t("visitors.showAll", { count: items.length })}
            </Button>
          )}
        </div>
      )}
      <Dialog open={!!declining} onOpenChange={(o) => !o && setDeclining(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {t("visitors.declineConfirm", { count: declining?.length ?? 0 })}
            </DialogTitle>
            <DialogDescription>{t("visitors.declineConfirmHint")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setDeclining(null)}>
              {t("visitors.cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={decide.isPending}
              onClick={() => declining && run(declining, false)}
            >
              {t("visitors.decline")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function Picture({ photo }: { photo: VisitorPhoto }) {
  const image = useVisitorPhotoImage(photo);
  const Icon = photo.kind === "video" ? Film : ImageIcon;
  return (
    <span className="relative grid aspect-square place-items-center overflow-hidden rounded-xl bg-secondary text-muted-foreground">
      <PhotoPicture
        blob={image.data}
        hash={null}
        fallback={<Icon className="size-6" strokeWidth={1.5} aria-hidden />}
      />
    </span>
  );
}
