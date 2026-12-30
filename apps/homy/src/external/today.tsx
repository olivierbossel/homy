import { useExternalApps } from "@homy/core";
import { useTranslation } from "react-i18next";
import { TodayPanel } from "@/components/today-panel";
import { useSeen } from "@/lib/seen";
import { externalIcon, externalPath, words } from ".";
import { ExternalFrame } from "./frame";

/** A frame costs a page of memory: on a phone, more would slow Today down. */
const MOST = 3;

/** Today: the cards of the added apps that have one. */
export function ExternalToday() {
  const { data } = useExternalApps();
  return (data ?? [])
    .filter((a) => a.mine && a.manifest.today)
    .slice(0, MOST)
    .map((a) => <Card key={a.manifest.id} app={a} />);
}

type App = NonNullable<ReturnType<typeof useExternalApps>["data"]>[number];

function Card({ app }: { app: App }) {
  const { i18n } = useTranslation();
  const [ref, seen] = useSeen<HTMLDivElement>();
  const { id } = app.manifest;
  const name = words(app.manifest.name, i18n.language);
  const Icon = externalIcon(app);
  return (
    <TodayPanel id={id} icon={<Icon />} title={name} to={externalPath(id)}>
      <div ref={ref} className="min-h-36">
        {seen && <ExternalFrame app={app} name={name} card />}
      </div>
    </TodayPanel>
  );
}
