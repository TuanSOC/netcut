import { ShieldCheck } from "lucide-react";
import { useState } from "react";
import { AlertList } from "@/components/alert-list";
import { Empty, Panel } from "@/components/common";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { useAction } from "@/hooks/use-action";
import { useT } from "@/i18n";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { SEVERITIES } from "@/types";

export default function Alerts() {
  const { t } = useT();
  const alerts = useApp((s) => s.alerts);
  const refresh = useApp((s) => s.refreshAlerts);
  const { busy, run } = useAction();
  const [severity, setSeverity] = useState("all");
  const [acked, setAcked] = useState(false);
  const shown = alerts.filter((a) => (acked || !a.acknowledged) && (severity === "all" || a.severity === severity));
  return (
    <div className="space-y-4">
      <div className="flex items-center gap-4">
        <Select value={severity} onValueChange={setSeverity}>
          <SelectTrigger className="w-44" aria-label={t("dev.status")}><SelectValue /></SelectTrigger>
          <SelectContent><SelectItem value="all">{t("common.all")}</SelectItem>{SEVERITIES.map((s) => <SelectItem key={s} value={s}>{t(`sev.${s}`)}</SelectItem>)}</SelectContent>
        </Select>
        <div className="flex items-center gap-2"><Switch id="acked" checked={acked} onCheckedChange={setAcked} /><Label htmlFor="acked">{t("alerts.showAcked")}</Label></div>
        <Button className="ml-auto" variant="outline" disabled={busy || alerts.every((a) => a.acknowledged)} onClick={() => run(async () => { await api.acknowledgeAlerts(null); await refresh(); })}>{t("alerts.ackAll")}</Button>
      </div>
      <Panel>{shown.length === 0 ? <Empty icon={ShieldCheck} title={t("alerts.empty")} hint={t("alerts.emptyHint")} /> : <AlertList alerts={shown} />}</Panel>
      <p className="text-xs text-muted-foreground">{t("alerts.passive")}</p>
    </div>
  );
}
