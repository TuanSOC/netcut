import { useState } from "react";
import { Mono, Panel } from "@/components/common";
import { Field } from "@/components/device-sheet";
import { ScanButton, ScanStatus } from "@/components/scan-controls";
import { ScanTable } from "@/components/scan-table";
import { Input } from "@/components/ui/input";
import { useNetwork } from "@/hooks/use-network";
import { useT } from "@/i18n";
import { bitrate } from "@/lib/format";
import { useApp } from "@/stores/app";

export default function Scanner() {
  const { t } = useT();
  const { active } = useNetwork();
  const { interfaces, scans, scan } = useApp();
  const [cidr, setCidr] = useState("");
  return (
    <div className="grid grid-cols-3 gap-4">
      <Panel className="col-span-2">
        <div className="space-y-5 p-5">
          <div className="flex items-start gap-3">
            <div className="flex-1">
              <Field id="cidr" label={t("scan.range")} hint={t("scan.rangeHint")}>
                <Input id="cidr" className="font-mono" maxLength={64} spellCheck={false} disabled={!!scan} placeholder={active?.scanCidr ?? "192.168.1.0/24"} value={cidr} onChange={(e) => setCidr(e.target.value)} />
              </Field>
            </div>
            <div className="pt-5"><ScanButton cidr={cidr} /></div>
          </div>
          <ScanStatus />
        </div>
      </Panel>
      <Panel title={t("scan.how")}><div className="space-y-3 p-4 text-muted-foreground"><p>{t("scan.howText")}</p><p>{t("scan.own")}</p></div></Panel>
      <Panel className="col-span-3" title={t("iface.all")}>
        <ul className="divide-y">
          {interfaces.map((i) => (
            <li key={i.id} className="grid grid-cols-[1fr_7rem_8rem_12rem_10rem_7rem] items-center gap-4 px-4 py-2.5">
              <div className="min-w-0"><p className="truncate font-medium">{i.name}</p><p className="truncate text-xs text-muted-foreground">{i.description}</p></div>
              <span>{t(`kind.${i.kind}`)}</span>
              <span className={i.up ? "text-online" : "text-muted-foreground"}>{t(i.up ? "iface.up" : "iface.down")}</span>
              <Mono>{i.ipv4.map((a) => `${a.address}/${a.prefix}`).join(", ")}</Mono>
              <Mono>{i.gateways.join(", ")}</Mono>
              <span className="text-right tabular-nums">{i.linkSpeedBps && i.up ? bitrate(i.linkSpeedBps) : ""}</span>
            </li>
          ))}
        </ul>
      </Panel>
      <Panel className="col-span-3" title={t("scan.recent")}><ScanTable scans={scans.slice(0, 8)} /></Panel>
    </div>
  );
}
