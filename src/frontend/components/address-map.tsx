import { cn } from "cn";
import { memo, useMemo } from "react";
import { useT } from "@/i18n";
import { deviceName, intToIp, ipToInt } from "@/lib/format";
import { useApp } from "@/stores/app";
import type { Device } from "@/types";

/** /24 blocks to draw. Large ranges only show blocks that contain a device. */
export function mapBlocks(cidr: string, devices: Device[]): { base: number; size: number }[] {
  const [ip, p] = cidr.split("/");
  const size = 2 ** (32 - Number(p));
  const start = ipToInt(ip);
  if (size <= 256) return [{ base: start, size }];
  const used = new Set(devices.map((d) => Math.floor(ipToInt(d.ip) / 256) * 256));
  return Array.from({ length: size / 256 }, (_, i) => ({ base: start + i * 256, size: 256 }))
    .filter((b) => used.has(b.base));
}

function tone(d: Device): string {
  if (!d.online) return "border border-muted-foreground bg-transparent";
  if (d.trust === "flagged") return "bg-critical";
  if (d.trust === "trusted" || d.isLocal) return "bg-online";
  return "bg-warn";
}

/** One cell per address in the subnet, coloured by what is really there. */
export const AddressMap = memo(function AddressMap({ cidr, devices }: { cidr: string; devices: Device[] }) {
  const { t } = useT();
  const select = useApp((s) => s.select);
  const blocks = useMemo(() => mapBlocks(cidr, devices), [cidr, devices]);
  const byIp = useMemo(() => {
    const m = new Map<number, Device>();
    for (const d of devices) for (const ip of [...d.otherIps, d.ip]) m.set(ipToInt(ip), d);
    return m;
  }, [devices]);
  const legend: [string, string][] = [
    [t("trust.trusted"), "bg-online"], [t("map.unverified"), "bg-warn"], [t("map.flagged"), "bg-critical"],
    [t("status.offline"), "border border-muted-foreground"], [t("map.free"), "bg-empty-cell"],
  ];
  return (
    <div className="space-y-4">
      {blocks.map(({ base, size }) => (
        <div key={base} className="flex gap-2">
          <div className="grid shrink-0 content-between py-0.5 text-right font-mono text-[0.6875rem] text-muted-foreground">
            <span>.{base % 256}</span>
            {size > 32 && <span>.{(base + size - 32) % 256}</span>}
          </div>
          <div className="grid flex-1 grid-cols-[repeat(32,minmax(0,1fr))] gap-[3px]">
            {Array.from({ length: size }, (_, i) => {
              const d = byIp.get(base + i);
              const ip = intToIp(base + i);
              if (!d) return <span key={i} title={ip} className="h-5 rounded-[3px] bg-empty-cell" />;
              const label = `${ip} ${deviceName(d) ?? d.vendor ?? t("dev.unnamed")}, ${t(d.online ? "status.online" : "status.offline")}, ${t(`trust.${d.trust}`)}`;
              return (
                <button
                  key={i} type="button" title={label} aria-label={label} onClick={() => select(d.id)}
                  className={cn("h-5 rounded-[3px] transition-transform hover:scale-125", tone(d))}
                />
              );
            })}
          </div>
        </div>
      ))}
      <ul className="flex flex-wrap gap-x-5 gap-y-1 text-xs text-muted-foreground">
        {legend.map(([text, cls]) => (
          <li key={text} className="flex items-center gap-1.5"><span className={cn("size-3 rounded-[3px]", cls)} />{text}</li>
        ))}
      </ul>
    </div>
  );
});
