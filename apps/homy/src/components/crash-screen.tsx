import { useHomy, useSession } from "@homy/core";
import { House, MessageSquareWarning, RotateCw, TriangleAlert } from "lucide-react";
import { Component, type ReactNode, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { reportProblem } from "@/components/report-problem";
import { Button } from "@/components/ui/button";

/** Instead of a page that failed while showing. */
export function CrashScreen({ error }: { error: unknown }) {
  const { t } = useTranslation();
  const { problems } = useHomy();
  const signedIn = useSession((s) => !!s.token);
  useEffect(() => problems.capture("crash", error), [problems, error]);
  return (
    <div role="alert" className="grid min-h-[70dvh] place-items-center p-6">
      <div className="panel grid w-full max-w-md gap-5 p-8 text-center">
        <span className="mx-auto grid size-12 place-items-center rounded-full bg-secondary">
          <TriangleAlert className="size-5" aria-hidden />
        </span>
        <div className="grid gap-2">
          <h1 className="text-2xl font-light tracking-tight text-balance">{t("crash.title")}</h1>
          <p className="text-muted-foreground">{t("crash.hint")}</p>
        </div>
        <div className="grid gap-3">
          {/* The whole app starts again: the page may have failed for an old version of it. */}
          <Button className="h-11 rounded-full px-5" onClick={() => window.location.reload()}>
            <RotateCw /> {t("crash.retry")}
          </Button>
          <Button
            variant="outline"
            className="h-11 rounded-full px-5"
            onClick={() => window.location.assign("/")}
          >
            <House /> {t("crash.today")}
          </Button>
          {signedIn && (
            <Button
              variant="ghost"
              className="h-11 rounded-full px-5"
              onClick={() => reportProblem()}
            >
              <MessageSquareWarning /> {t("report.title")}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

/** Around the whole app, for what fails outside its pages. */
export class AppBoundary extends Component<{ children: ReactNode }, { error: unknown }> {
  state: { error: unknown } = { error: null };
  static getDerivedStateFromError(error: unknown) {
    return { error: error ?? new Error("unknown") };
  }
  render() {
    return this.state.error ? <CrashScreen error={this.state.error} /> : this.props.children;
  }
}
