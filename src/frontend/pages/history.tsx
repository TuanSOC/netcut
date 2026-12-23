import { AlertList } from "@/components/alert-list";
import { Panel } from "@/components/common";
import { ScanTable } from "@/components/scan-table";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useT } from "@/i18n";
import { useApp } from "@/stores/app";

export default function HistoryPage() {
  const { t } = useT();
  const { scans, alerts } = useApp();
  return (
    <Tabs defaultValue="scans">
      <TabsList><TabsTrigger value="scans">{t("hist.scans")}</TabsTrigger><TabsTrigger value="alerts">{t("hist.alerts")}</TabsTrigger></TabsList>
      <TabsContent value="scans" className="pt-2"><Panel><ScanTable scans={scans} /></Panel></TabsContent>
      <TabsContent value="alerts" className="pt-2"><Panel>{alerts.length ? <AlertList alerts={alerts} /> : <p className="p-4 text-muted-foreground">{t("overview.noAlerts")}</p>}</Panel></TabsContent>
    </Tabs>
  );
}
