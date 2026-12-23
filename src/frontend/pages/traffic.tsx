import { Unplug } from "lucide-react";
import { useEffect, useState } from "react";
import { Empty, Panel } from "@/components/common";
import { TrafficChart, TrafficLegend } from "@/components/traffic-chart";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useNetwork } from "@/hooks/use-network";
import { errorText, useT } from "@/i18n";
import { bitrate, bytes, dateTime, number } from "@/lib/format";
import { api, toAppError } from "@/services/api";
import { useApp } from "@/stores/app";
import type { AppError, TrafficPoint } from "@/types";

const RANGES = { live: 0, "1h": 60, "24h": 1440, "7d": 10080 } as const;
type Range = keyof typeof RANGES;

export default function Traffic() {
  const { t, lang } = useT();
  const { active } = useNetwork();
  const live = useApp((s) => (active ? s.traffic[active.id] : undefined));
  const [range, setRange] = useState<Range>("live");
  const [history, setHistory] = useState<TrafficPoint[] | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const id = active?.id;

  useEffect(() => {
    if (!id || range === "live") return;
    let alive = true;
    setHistory(null);
    setError(null);
    const load = () => api.trafficHistory(id, RANGES[range]).then((p) => alive && setHistory(p), (e) => alive && setError(toAppError(e)));
    void load();
    const timer = setInterval(load, 60_000);
    return () => { alive = false; clearInterval(timer); };
  }, [id, range]);

  if (!active) return <Panel><Empty icon={Unplug} title={t("iface.none")} hint={t("iface.noneHint")} /></Panel>;
  const last = live?.at(-1);
  const points = range === "live" ? (live ?? []) : history;
  const stats: [string, string, string][] = last ? [
    [t("traffic.down"), bitrate(last.rxBps), ""], [t("traffic.up"), bitrate(last.txBps), ""],
    [t("traffic.util"), last.utilization === null ? t("common.none") : `${last.utilization.toFixed(1)}%`, last.linkBps ? bitrate(last.linkBps) : ""],
    [t("traffic.received"), bytes(last.rxBytes), t("traffic.packets", { count: number(last.rxPackets, lang) })],
    [t("traffic.sent"), bytes(last.txBytes), t("traffic.packets", { count: number(last.txPackets, lang) })],
  ] : [];
  return (
    <div className="space-y-4">
      <Panel title={`${t("traffic.local")}: ${active.name}`} action={<span className="text-xs text-muted-foreground">{t("traffic.sinceBoot")}</span>}>
        {stats.length === 0 ? <div className="p-4"><Skeleton className="h-14 w-full" /></div> : (
          <dl className="grid grid-cols-5 divide-x py-4">
            {stats.map(([label, value, sub]) => (
              <div key={label} className="px-4"><dt className="text-xs text-muted-foreground">{label}</dt><dd className="text-xl font-semibold">{value}</dd><dd className="text-xs text-muted-foreground">{sub}</dd></div>
            ))}
          </dl>
        )}
      </Panel>
      <Panel title={t("traffic.chart")} action={
        <div className="flex items-center gap-5"><TrafficLegend />
          <Tabs value={range} onValueChange={(v) => setRange(v as Range)}><TabsList>{(Object.keys(RANGES) as Range[]).map((r) => <TabsTrigger key={r} value={r}>{t(`traffic.${r}`)}</TabsTrigger>)}</TabsList></Tabs>
        </div>}>
        <div className="p-4">
          {error ? <p className="py-16 text-center text-critical">{errorText(t, error)}</p>
            : points === null ? <Skeleton className="h-64 w-full" />
            : points.length < 2 ? <p className="py-16 text-center text-muted-foreground">{t(range === "live" ? "traffic.collecting" : "traffic.empty")}</p>
            : <>
                <TrafficChart points={points} height={260} days={range === "7d"} />
                <details className="mt-3"><summary className="w-fit cursor-pointer text-muted-foreground">{t("traffic.table")}</summary>
                  <div className="mt-2 max-h-64 overflow-auto"><table className="w-full text-left tabular-nums">
                    <thead className="text-xs text-muted-foreground"><tr><th className="py-1 font-medium">{t("traffic.time")}</th><th className="font-medium">{t("traffic.down")}</th><th className="font-medium">{t("traffic.up")}</th></tr></thead>
                    <tbody>{points.toReversed().map((p) => <tr key={p.at}><td className="py-0.5">{dateTime(p.at, lang)}</td><td>{bitrate(p.rxBps)}</td><td>{bitrate(p.txBps)}</td></tr>)}</tbody>
                  </table></div>
                </details>
              </>}
        </div>
      </Panel>
      <Panel title={t("traffic.source")}>
        <ul className="grid grid-cols-3 divide-x">
          <li className="p-4"><p className="font-medium">{t("traffic.local")}</p><p className="text-muted-foreground">{t("traffic.localText")}</p></li>
          {(["traffic.router", "traffic.device"] as const).map((k) => (
            <li key={k} className="p-4"><p className="font-medium">{t(k)}: {t("traffic.unavailable")}</p><p className="text-muted-foreground">{t("traffic.unavailableText")}</p></li>
          ))}
        </ul>
      </Panel>
    </div>
  );
}
