import { useEffect, useState } from "react";
import { useT } from "@/i18n";
import { api } from "@/services/api";
import type { LatencyPoint } from "@/types";

/** A small sparkline of recent ping times for one device. Renders nothing until
 * at least two samples exist, so it never shows an empty box. */
export function Latency({ deviceId }: { deviceId: number }) {
  const { t } = useT();
  const [points, setPoints] = useState<LatencyPoint[] | null>(null);
  useEffect(() => {
    let live = true;
    api.deviceLatency(deviceId).then((p) => live && setPoints(p ?? [])).catch(() => live && setPoints([]));
    return () => { live = false; };
  }, [deviceId]);
  if (!points || points.length < 2) return null;
  const values = points.map((p) => p.rttMs);
  const [min, max] = [Math.min(...values), Math.max(...values)];
  const [w, h] = [200, 36];
  const span = Math.max(1, max - min);
  const path = points
    .map((p, i) => `${i ? "L" : "M"}${((i / (points.length - 1)) * w).toFixed(1)} ${(h - 2 - ((p.rttMs - min) / span) * (h - 4)).toFixed(1)}`)
    .join(" ");
  return (
    <div className="space-y-1">
      <svg viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" role="img" aria-label={t("dev.latencyChart")}
        className="h-9 w-full max-w-[220px] text-online">
        <path d={path} fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
      </svg>
      <p className="text-xs text-muted-foreground">{t("dev.latencyRange", { last: values[values.length - 1], min, max })}</p>
    </div>
  );
}
