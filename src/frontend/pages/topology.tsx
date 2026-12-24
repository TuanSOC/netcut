import { Network } from "lucide-react";
import { useState } from "react";
import { Empty, Panel } from "@/components/common";
import { NetworkGraph } from "@/components/network-graph";
import { ScanButton } from "@/components/scan-controls";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { useNetwork } from "@/hooks/use-network";
import { useT } from "@/i18n";
import type { Device } from "@/types";

export function layers(devices: Device[]) {
  const rest = devices.filter((d) => !d.isGateway && !d.isLocal);
  return {
    gateway: devices.find((d) => d.isGateway),
    local: devices.find((d) => d.isLocal),
    segment: rest.filter((d) => d.mac),
    routed: rest.filter((d) => !d.mac),
  };
}

export default function Topology() {
  const { t } = useT();
  const { here } = useNetwork();
  const [offline, setOffline] = useState(true);

  if (here.length === 0) {
    return <Panel><Empty icon={Network} title={t("topo.empty")} action={<ScanButton />} /></Panel>;
  }

  return (
    <div className="flex h-full flex-col gap-3">
      <div className="flex shrink-0 items-center justify-between gap-6 px-1">
        <p className="text-sm text-muted-foreground">{t("topo.graphHint")}</p>
        <div className="flex items-center gap-2">
          <Switch id="off" checked={offline} onCheckedChange={setOffline} />
          <Label htmlFor="off" className="whitespace-nowrap">{t("topo.showOffline")}</Label>
        </div>
      </div>
      <div className="min-h-0 flex-1 rounded-lg border">
        <NetworkGraph devices={here} showOffline={offline} />
      </div>
    </div>
  );
}
