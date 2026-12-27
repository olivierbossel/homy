import type { Problems } from "@homy/core";
import type { i18n } from "i18next";
import { toast } from "sonner";
import { reportProblem } from "@/components/report-problem";

/**
 * Error messages offer to report the problem when something failed that the member couldn't
 * expect. The pages keep calling `toast.error`.
 */
export function offerReports(problems: Problems, i18n: i18n) {
  const plain = toast.error;
  toast.error = (message, options) =>
    plain(
      message,
      problems.justFailed()
        ? {
            duration: 10_000,
            action: { label: i18n.t("report.short"), onClick: () => reportProblem() },
            ...options,
          }
        : options,
    );
}
