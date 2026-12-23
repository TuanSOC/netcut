import { cn } from "cn";
import { Network } from "lucide-react";
import { useState } from "react";
import { CATEGORY_ICON, Empty, Panel } from "@/components/common";
import { ScanButton } from "@/components/scan-controls";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { useNetwork } from "@/hooks/use-network";
import { useT } from "@/i18n";
import { deviceName } from "@/lib/format";
import { useApp } from "@/stores/app";
import { CATEGORIES, type Device } from "@/types";

/** Groups by evidence, not by guesswork: a MAC means the device answered ARP. */
export function layers(devices: Device[]) {
  const rest = devices.filter((d) => !d.isGateway && !d.isLocal);
  return {
    gateway: devices.find((d) => d.isGateway),
    local: devices.find((d) => d.isLocal),
    segment: rest.filter((d) => d.mac),
    routed: rest.filter((d) => !d.mac),
  };
}

function Node({ d, strong }: { d: Device; strong?: boolean }) {
  const { t } = useT();
  const select = useApp((s) => s.select);
  const Icon = CATEGORY_ICON[d.category];
  return (
    <button type="button" onClick={() => select(d.id)}
      className={cn("flex w-52 items-center gap-3 rounded-md border bg-card px-3 py-2 text-left hover:bg-accent", strong && "border-primary", !d.online && "border-dashed opacity-60")}>
      <Icon className={cn("size-5 shrink-0", d.trust === "flagged" ? "text-critical" : d.online ? "text-online" : "text-muted-foreground")} />
      <span className="min-w-0">
        <span className="block truncate font-medium">{deviceName(d) ?? d.vendor ?? t("dev.unnamed")}</span>
        <span className="block font-mono text-xs text-muted-foreground">{d.ip}</span>
      </span>
    </button>
  );
}

export default function Topology() {
  const { t } = useT();
  const { here } = useNetwork();
  const [offline, setOffline] = useState(true);
  if (here.length === 0) return <Panel><Empty icon={Network} title={t("topo.empty")} action={<ScanButton />} /></Panel>;
  const { gateway, local, segment, routed } = layers(here.filter((d) => offline || d.online || d.isGateway));
  const group = (list: Device[], title: string, hint: string) => list.length > 0 && (
    <section className="rounded-lg border border-dashed p-4">
      <h2 className="font-medium">{title}</h2>
      <p className="mb-4 text-xs text-muted-foreground">{hint}</p>
      <div className="space-y-4">
        {CATEGORIES.map((c) => [c, list.filter((d) => d.category === c)] as const).filter(([, l]) => l.length > 0).map(([c, l]) => (
          <div key={c}><h3 className="mb-2 text-xs text-muted-foreground">{t(`cat.${c}`)} ({l.length})</h3><div className="flex flex-wrap gap-2">{l.map((d) => <Node key={d.id} d={d} />)}</div></div>
        ))}
      </div>
    </section>
  );
  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between gap-6">
        <p className="max-w-3xl text-muted-foreground">{t("topo.note")}</p>
        <div className="flex items-center gap-2"><Switch id="off" checked={offline} onCheckedChange={setOffline} /><Label htmlFor="off" className="whitespace-nowrap">{t("topo.showOffline")}</Label></div>
      </div>
      <div className="flex items-center justify-center">
        {local && <Node d={local} strong />}
        {local && gateway && <div className="relative h-px w-64 bg-primary"><span className="absolute inset-x-0 -top-6 text-center text-xs text-muted-foreground">{t("topo.route")}</span></div>}
        {gateway && <Node d={gateway} strong />}
      </div>
      {group(segment, t("topo.segment"), t("topo.segmentHint"))}
      {group(routed, t("topo.routed"), t("topo.routedHint"))}
    </div>
  );
}
