import { useCallback, useState } from "react";
import { toast } from "sonner";
import { errorText, useT } from "@/i18n";
import { toAppError } from "@/services/api";

/** Runs an async action with a busy flag and shows failures as a toast. */
export function useAction() {
  const { t } = useT();
  const [busy, setBusy] = useState(false);
  const run = useCallback(async (fn: () => Promise<unknown>): Promise<boolean> => {
    setBusy(true);
    try {
      await fn();
      return true;
    } catch (e) {
      toast.error(errorText(t, toAppError(e)));
      return false;
    } finally {
      setBusy(false);
    }
  }, [t]);
  return { busy, run };
}
