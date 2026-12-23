import { Radar, Square } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { useAction } from "@/hooks/use-action";
import { useT } from "@/i18n";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";

export function ScanButton({ cidr }: { cidr?: string }) {
  const { t } = useT();
  const scanning = useApp((s) => s.scan !== null);
  const connected = useApp((s) => s.activeId !== null);
  const { busy, run } = useAction();
  if (scanning) {
    return <Button variant="outline" disabled={busy} onClick={() => run(api.cancelScan)}><Square />{t("scan.stop")}</Button>;
  }
  return (
    <Button disabled={busy || !connected} onClick={() => run(() => useApp.getState().startScan(cidr))}>
      <Radar />{t("scan.start")}
    </Button>
  );
}

export function ScanStatus() {
  const { t } = useT();
  const scan = useApp((s) => s.scan);
  if (!scan) return null;
  return (
    <div className="space-y-2" role="status">
      <div className="flex justify-between gap-4">
        <span className="font-medium">{t("scan.running", { cidr: scan.cidr })}</span>
        <span className="text-muted-foreground tabular-nums">{t("scan.progress", { ...scan })}</span>
      </div>
      <Progress value={(scan.scanned / Math.max(1, scan.total)) * 100} aria-label={t("scan.running", { cidr: scan.cidr })} />
    </div>
  );
}
