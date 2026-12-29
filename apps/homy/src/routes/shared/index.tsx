import { useIsGuest } from "@homy/core";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { Link2, Search, UsersRound } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { PageHeader } from "@/components/page-bar";
import { Input } from "@/components/ui/input";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { SharedItems } from "./items";
import { SharedLinks } from "./links";
import type { SharedFilters, SharedSearch } from "./parts";

/**
 * Everything the member shares: by link, and in Homy with the others. Guests make no links, so
 * they only have the second.
 */
export function SharedPage() {
  const { t } = useTranslation();
  const guest = useIsGuest();
  const navigate = useNavigate();
  // The address holds the tab and the filters, so that going back finds them.
  const { tab, ...filters }: SharedSearch = useSearch({ strict: false });
  const [text, setText] = useState("");
  const [search, setSearch] = useState("");
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const id = setTimeout(() => setSearch(text.trim()), 250);
    return () => clearTimeout(id);
  }, [text]);

  const go = (to: SharedSearch) => void navigate({ to: "/shared", search: to, replace: true });
  const shown: SharedFilters = { ...filters, set: (change) => go({ tab, ...filters, ...change }) };
  const items = <SharedItems filters={shown} search={search} />;
  const label = t("shared.search");

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("shared.title")}
        subtitle={<p className="mt-1 text-sm text-muted-foreground">{t("shared.hint")}</p>}
        search={{ value: text, onChange: setText, label, field }}
      />
      <section className="panel grid grid-cols-[minmax(0,1fr)] gap-4 p-(--panel-pad)">
        <Tabs
          value={guest || tab === "homy" ? "homy" : "links"}
          // The kinds of one aren't those of the other.
          onValueChange={(v) => go({ tab: v === "homy" ? "homy" : undefined })}
          className="grid grid-cols-[minmax(0,1fr)] gap-4"
        >
          <div className="flex flex-wrap items-center gap-2">
            {!guest && (
              <TabsList aria-label={t("shares.ways")}>
                <TabsTrigger value="links">
                  <Link2 />
                  {t("shares.wayLink")}
                </TabsTrigger>
                <TabsTrigger value="homy">
                  <UsersRound />
                  {t("shares.wayPeople")}
                </TabsTrigger>
              </TabsList>
            )}
            <div className="relative min-w-0 flex-1 basis-56">
              <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
              <Input
                ref={field}
                type="search"
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder={label}
                aria-label={label}
                className="h-11 rounded-full pl-10 text-ellipsis"
              />
            </div>
          </div>
          {guest ? (
            items
          ) : (
            <>
              <TabsContent value="links" className="grid grid-cols-[minmax(0,1fr)] gap-4">
                <SharedLinks filters={shown} search={search} />
              </TabsContent>
              <TabsContent value="homy" className="grid grid-cols-[minmax(0,1fr)] gap-4">
                {items}
              </TabsContent>
            </>
          )}
        </Tabs>
      </section>
    </div>
  );
}
