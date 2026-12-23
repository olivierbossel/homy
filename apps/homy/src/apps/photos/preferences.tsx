import {
  albumOptions,
  type PhotoPreferences,
  useAlbums,
  useIsGuest,
  usePeople,
  usePhotoPreferences,
  usePhotoSettings,
  useSetPhotoMe,
  useSetPhotoPreferences,
} from "@homy/core";
import { Plus, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Choice, Group, NumberField, Toggle } from "@/components/settings-fields";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { errorMessage } from "@/lib/errors";
import { personName } from "./insights";

const NONE = "none";
const DEFAULT = "default";

/** My own Photos preferences: how the page looks and plays, my uploads, me in the photos, and
 * my memories. */
export function PhotoPreferencesPanel() {
  const { t } = useTranslation();
  const mine = usePhotoPreferences().data;
  const household = usePhotoSettings().data;
  const save = useSetPhotoPreferences();
  const setMe = useSetPhotoMe();
  const guest = useIsGuest();
  const albums = useAlbums().data ?? [];
  const people = usePeople(true).data ?? [];
  const [p, setP] = useState<PhotoPreferences | null>(null);
  useEffect(() => {
    if (mine) setP(mine.preferences);
  }, [mine]);
  if (!p || !mine) return null;

  const onError = (e: unknown) => {
    toast.error(errorMessage(e, t));
    setP(mine.preferences);
  };
  const saved = () => toast.success(t("photoPrefs.saved"), { id: "photo-prefs" });
  const update = (next: PhotoPreferences) => {
    setP(next);
    save.mutate(next, { onSuccess: saved, onError });
  };
  const set = <K extends keyof PhotoPreferences>(k: K, v: PhotoPreferences[K]) =>
    update({ ...p, [k]: v });
  const named = people.filter((x) => x.name);
  const hidden = people.filter((x) => p.hidden_people.includes(x.id));
  const householdSpace =
    household?.default_space === "mine" ? t("photoPrefs.startMine") : t("photoPrefs.startFamily");
  const me = mine.me;
  const whoOptions: [string, string][] = [
    [NONE, t("photoPrefs.whoNone")],
    ...people.map(
      (x) => [x.id, x.name || t("photoPrefs.whoUnnamed", { count: x.photos })] as [string, string],
    ),
  ];
  if (me && !people.some((x) => x.id === me)) whoOptions.push([me, t("photoPrefs.whoKeptOut")]);

  return (
    <div className="grid gap-8">
      <Group title={t("photoPrefs.display")}>
        <Choice
          label={t("photoPrefs.grid")}
          hint={t("photoPrefs.gridHint")}
          value={p.grid}
          disabled={false}
          onChange={(v) => set("grid", v as PhotoPreferences["grid"])}
          options={[
            ["small", t("photoPrefs.gridSmall")],
            ["medium", t("photoPrefs.gridMedium")],
            ["large", t("photoPrefs.gridLarge")],
          ]}
        />
        <Choice
          label={t("photoPrefs.grouping")}
          hint={t("photoPrefs.groupingHint")}
          value={p.grouping}
          disabled={false}
          onChange={(v) => set("grouping", v as PhotoPreferences["grouping"])}
          options={[
            ["day", t("photoPrefs.groupingDay")],
            ["month", t("photoPrefs.groupingMonth")],
            ["year", t("photoPrefs.groupingYear")],
          ]}
        />
        <Toggle
          label={t("photoPrefs.oldestFirst")}
          hint={t("photoPrefs.oldestFirstHint")}
          checked={p.oldest_first}
          disabled={false}
          onChange={(v) => set("oldest_first", v)}
        />
        <Choice
          label={t("photoPrefs.startView")}
          hint={t("photoPrefs.startViewHint")}
          value={p.start_view}
          disabled={false}
          onChange={(v) => set("start_view", v as PhotoPreferences["start_view"])}
          options={[
            ["all", t("photoPrefs.startAll")],
            ["mine", t("photoPrefs.startMine")],
            ["family", t("photoPrefs.startFamily")],
          ]}
        />
        <Toggle
          label={t("photoPrefs.hideDocuments")}
          hint={t("photoPrefs.hideDocumentsHint")}
          checked={p.hide_documents}
          disabled={false}
          onChange={(v) => set("hide_documents", v)}
        />
        <Toggle
          label={t("photoPrefs.details")}
          hint={t("photoPrefs.detailsHint")}
          checked={p.details}
          disabled={false}
          onChange={(v) => set("details", v)}
        />
      </Group>

      <Group title={t("photoPrefs.media")}>
        <Choice
          label={t("photoPrefs.live")}
          hint={t("photoPrefs.liveHint")}
          value={p.live}
          disabled={false}
          onChange={(v) => set("live", v as PhotoPreferences["live"])}
          options={[
            ["hover", t("photoPrefs.liveHover")],
            ["press", t("photoPrefs.livePress")],
            ["never", t("photoPrefs.liveNever")],
          ]}
        />
        <Toggle
          label={t("photoPrefs.videoSound")}
          hint={t("photoPrefs.videoSoundHint")}
          checked={p.video_sound}
          disabled={false}
          onChange={(v) => set("video_sound", v)}
        />
        <Choice
          label={t("photoPrefs.download")}
          hint={t("photoPrefs.downloadHint")}
          value={p.download}
          disabled={false}
          onChange={(v) => set("download", v as PhotoPreferences["download"])}
          options={[
            ["original", t("photoPrefs.downloadOriginal")],
            ["compatible", t("photoPrefs.downloadCompatible")],
          ]}
        />
      </Group>

      <Group title={t("photoPrefs.slideshow")}>
        <NumberField
          label={t("photoPrefs.slideshowSeconds")}
          unit={t("photoPrefs.slideshowUnit")}
          value={p.slideshow_seconds}
          min={2}
          max={30}
          disabled={false}
          onChange={(n) => set("slideshow_seconds", n)}
        />
        <Toggle
          label={t("photoPrefs.slideshowVideos")}
          hint={t("photoPrefs.slideshowVideosHint")}
          checked={p.slideshow_videos}
          disabled={false}
          onChange={(v) => set("slideshow_videos", v)}
        />
      </Group>

      <Group title={t("photoPrefs.uploads")}>
        <Choice
          label={t("photoPrefs.space")}
          hint={t("photoPrefs.spaceHint")}
          value={p.default_space ?? DEFAULT}
          disabled={false}
          onChange={(v) => set("default_space", v === DEFAULT ? null : (v as "family" | "mine"))}
          options={[
            [DEFAULT, t("photoPrefs.spaceDefault", { space: householdSpace })],
            ["family", t("photoPrefs.startFamily")],
            ["mine", t("photoPrefs.startMine")],
          ]}
        />
        <Choice
          label={t("photoPrefs.album")}
          hint={t("photoPrefs.albumHint")}
          value={p.default_album ?? NONE}
          disabled={false}
          onChange={(v) => set("default_album", v === NONE ? null : v)}
          options={[
            [NONE, t("photoPrefs.albumNone")],
            ...albumOptions(albums).map(({ album, path }) => [album.id, path] as [string, string]),
          ]}
        />
      </Group>

      {!guest && (
        <Group title={t("photoPrefs.you")}>
          <Choice
            label={t("photoPrefs.whoAmI")}
            hint={t("photoPrefs.whoAmIHint")}
            value={me ?? NONE}
            disabled={setMe.isPending}
            onChange={(v) =>
              setMe.mutate(
                { person_id: v === NONE ? null : v, keep_out: false },
                { onSuccess: saved, onError },
              )
            }
            options={whoOptions}
          />
          <Toggle
            label={t("photoPrefs.keepOut")}
            hint={t("photoPrefs.keepOutHint")}
            checked={mine.keep_out}
            disabled={!me || setMe.isPending}
            onChange={(v) =>
              setMe.mutate({ person_id: me ?? null, keep_out: v }, { onSuccess: saved, onError })
            }
          />
        </Group>
      )}

      <Group title={t("photoPrefs.memories")}>
        <Toggle
          label={t("photoPrefs.onThisDay")}
          hint={t("photoPrefs.onThisDayHint")}
          checked={p.on_this_day}
          disabled={false}
          onChange={(v) => set("on_this_day", v)}
        />
        <Toggle
          label={t("photoPrefs.newPhotos")}
          hint={t("photoPrefs.newPhotosHint")}
          checked={p.new_photos}
          disabled={false}
          onChange={(v) => set("new_photos", v)}
        />
        <div className="grid gap-2">
          <div>
            <p className="text-sm font-medium">{t("photoPrefs.hiddenPeople")}</p>
            <p className="text-sm text-muted-foreground">{t("photoPrefs.hiddenPeopleHint")}</p>
          </div>
          <ul className="flex flex-wrap gap-2">
            {hidden.map((x) => (
              <li key={x.id}>
                <Button
                  variant="secondary"
                  className="h-8 rounded-full pr-2 pl-3"
                  aria-label={t("photoPrefs.unhide", { name: personName(t, x) })}
                  onClick={() =>
                    set(
                      "hidden_people",
                      p.hidden_people.filter((id) => id !== x.id),
                    )
                  }
                >
                  {personName(t, x)}
                  <X aria-hidden />
                </Button>
              </li>
            ))}
            {named.some((x) => !p.hidden_people.includes(x.id)) && (
              <li>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button variant="outline" className="h-8 rounded-full px-3">
                      <Plus aria-hidden />
                      {t("photoPrefs.hide")}
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start" className="max-h-72">
                    {named
                      .filter((x) => !p.hidden_people.includes(x.id))
                      .map((x) => (
                        <DropdownMenuItem
                          key={x.id}
                          onSelect={() => set("hidden_people", [...p.hidden_people, x.id])}
                        >
                          {x.name}
                        </DropdownMenuItem>
                      ))}
                  </DropdownMenuContent>
                </DropdownMenu>
              </li>
            )}
          </ul>
        </div>
      </Group>
    </div>
  );
}
