import { Radar, Unplug } from "lucide-react";
import { AddressMap } from "@/components/address-map";
import { NetworkTimeline } from "@/components/network-timeline";
import { TopTalkers } from "@/components/top-talkers";
import { CATEGORY_ICON, Empty, Fields, Mono, Panel, SeverityTag, StatusDot } from "@/components/common";
import { ScanButton, ScanStatus } from "@/components/scan-controls";
import { TrafficChart, TrafficLegend } from "@/components/traffic-chart";
import { Button } from "@/components/ui/button";
import { useNetwork } from "@/hooks/use-network";
import { alertText, useT } from "@/i18n";
import { bitrate, deviceName, relative } from "@/lib/format";
import { useApp } from "@/stores/app";

export default function Overview() {
  const { t, lang } = useT();
  const { active, here } = useNetwork();
  const { go, select, alerts, scan, traffic, settings } = useApp();
  if (!active) {
    return <Panel><Empty icon={Unplug} title={t("iface.none")} hint={t(settings?.interfaceId ? "iface.missing" : "iface.noneHint")} /></Panel>;
  }
  const online = here.filter((d) => d.online).length;
  const samples = traffic[active.id] ?? [];
  const last = samples.at(-1);
  const counts: [string, number][] = [
    [t("overview.total"), here.length], [t("status.online"), online], [t("status.offline"), here.length - online],
    [t("overview.unknown"), here.filter((d) => d.trust === "unknown" && !d.isLocal).length],
  ];
  const viewAll = (page: "alerts" | "devices") => <Button variant="ghost" size="sm" onClick={() => go(page)}>{t("overview.viewAll")}</Button>;
  return (
    <div className="grid grid-cols-3 gap-4">
      <Panel className="col-span-2" title={t("overview.map")} action={<Mono>{active.scanCidr}</Mono>}>
        {here.length === 0 && !scan ? (
          <Empty icon={Radar} title={t("overview.start")} hint={t("overview.startHint")} action={<ScanButton />} />
        ) : (
          <div className="space-y-5 p-4">
            <dl className="grid grid-cols-4">
              {counts.map(([label, n]) => (
                <div key={label} className="flex flex-col-reverse"><dt className="text-xs text-muted-foreground">{label}</dt><dd className="text-2xl font-semibold tabular-nums">{n}</dd></div>
              ))}
            </dl>
            <ScanStatus />
            {active.scanCidr && <AddressMap cidr={active.scanCidr} devices={here} />}
          </div>
        )}
      </Panel>
      <Panel title={active.name} action={<span className="text-xs text-muted-foreground">{t(`kind.${active.kind}`)}</span>}>
        <div className="p-4">
          <Fields rows={[
            [t("iface.address"), <Mono>{active.ipv4[0]?.address}</Mono>],
            [t("iface.gateway"), active.gateways.length > 0 && <Mono>{active.gateways.join(", ")}</Mono>],
            [t("iface.mask"), <Mono>{active.ipv4[0]?.netmask}</Mono>],
            [t("iface.dns"), active.dnsServers.length > 0 && <Mono>{active.dnsServers.join(", ")}</Mono>],
            [t("iface.mac"), active.mac && <Mono>{active.mac}</Mono>],
            [t("iface.speed"), active.linkSpeedBps && bitrate(active.linkSpeedBps)],
          ]} />
        </div>
      </Panel>
      <Panel className="col-span-2 self-start" title={t("overview.throughput")} action={<TrafficLegend />}>
        <div className="p-4">
          {last && <p className="mb-2 flex gap-6 tabular-nums"><span>{t("traffic.down")} <b>{bitrate(last.rxBps)}</b></span><span>{t("traffic.up")} <b>{bitrate(last.txBps)}</b></span></p>}
          {samples.length > 1 ? <TrafficChart points={samples} height={180} /> : <p className="py-16 text-center text-muted-foreground">{t("traffic.collecting")}</p>}
        </div>
      </Panel>
      <div className="col-span-3"><NetworkTimeline /></div>
      <div className="space-y-4">
        <TopTalkers />
        <Panel title={t("overview.recentAlerts")} action={viewAll("alerts")}>
          {alerts.length === 0 ? <p className="p-4 text-muted-foreground">{t("overview.noAlerts")}</p> : (
            <ul className="divide-y">{alerts.slice(0, 4).map((a) => (
              <li key={a.id} className="space-y-0.5 px-4 py-2.5">
                <div className="flex justify-between text-xs"><SeverityTag severity={a.severity} /><span className="text-muted-foreground">{relative(a.at, lang)}</span></div>
                <p>{alertText(t, a).title}</p>
              </li>
            ))}</ul>
          )}
        </Panel>
        <Panel title={t("overview.latest")} action={viewAll("devices")}>
          {here.length === 0 ? <p className="p-4 text-muted-foreground">{t("dev.empty")}</p> : (
            <ul className="divide-y">{[...here].sort((a, b) => b.firstSeen - a.firstSeen || b.id - a.id).slice(0, 5).map((d) => {
              const Icon = CATEGORY_ICON[d.category];
              return (
                <li key={d.id}>
                  <button type="button" className="flex w-full items-center gap-3 px-4 py-2 text-left hover:bg-accent" onClick={() => select(d.id)}>
                    <Icon className="size-4 shrink-0 text-muted-foreground" />
                    <span className="min-w-0 flex-1 truncate">{deviceName(d) ?? d.vendor ?? t("dev.unnamed")}</span>
                    <Mono>{d.ip}</Mono><StatusDot online={d.online} label={false} />
                  </button>
                </li>
              );
            })}</ul>
          )}
        </Panel>
      </div>
    </div>
  );
}
