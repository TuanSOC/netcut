import { Mono } from "@/components/common";
import { useT } from "@/i18n";
import { dateTime } from "@/lib/format";
import type { ScanSession } from "@/types";

export function ScanTable({ scans }: { scans: ScanSession[] }) {
  const { t, lang } = useT();
  if (scans.length === 0) return <p className="p-4 text-muted-foreground">{t("scan.none")}</p>;
  const heads = ["scan.when", "iface.subnet", "scan.statusCol", "scan.origin", "scan.scanned", "scan.found", "scan.new", "scan.duration"] as const;
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left">
        <thead className="text-xs text-muted-foreground"><tr className="border-b">{heads.map((h) => <th key={h} className="px-4 py-2 font-medium">{t(h)}</th>)}</tr></thead>
        <tbody>
          {scans.map((s) => (
            <tr key={s.id} className="border-b last:border-0" title={s.error ?? undefined}>
              <td className="px-4 py-2 whitespace-nowrap">{dateTime(s.startedAt, lang)}</td>
              <td className="px-4 py-2"><Mono>{s.cidr}</Mono></td>
              <td className={s.status === "failed" ? "px-4 py-2 text-critical" : "px-4 py-2"}>{t(`scan.status.${s.status}`)}</td>
              <td className="px-4 py-2">{t(`scan.origin.${s.origin}`)}</td>
              <td className="px-4 py-2 tabular-nums">{s.hostsScanned}/{s.hostsTotal}</td>
              <td className="px-4 py-2 tabular-nums">{s.hostsFound}</td>
              <td className="px-4 py-2 tabular-nums">{s.newDevices}</td>
              <td className="px-4 py-2 tabular-nums">{s.finishedAt ? `${((s.finishedAt - s.startedAt) / 1000).toFixed(1)} s` : ""}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
