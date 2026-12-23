import { CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { useT } from "@/i18n";
import { bitrate } from "@/lib/format";
import type { TrafficPoint } from "@/types";

export function TrafficLegend() {
  const { t } = useT();
  return (
    <ul className="flex gap-4 text-xs text-muted-foreground">
      <li className="flex items-center gap-1.5"><span className="h-0.5 w-4 rounded bg-rx" />{t("traffic.down")}</li>
      <li className="flex items-center gap-1.5"><span className="h-0.5 w-4 rounded bg-tx" />{t("traffic.up")}</li>
    </ul>
  );
}

export function TrafficChart({ points, height = 240, days = false }: { points: TrafficPoint[]; height?: number; days?: boolean }) {
  const { t, lang } = useT();
  const time = (ms: number, full = false) =>
    new Intl.DateTimeFormat(lang === "vi" ? "vi-VN" : "en-GB", {
      hour: "2-digit", minute: "2-digit",
      ...(full ? { second: "2-digit" } : {}), ...(days ? { day: "2-digit", month: "2-digit" } : {}),
    }).format(ms);
  // Minute labels would repeat on the live view.
  const short = points.length > 0 && points[points.length - 1].at - points[0].at < 600_000;
  const axis = { stroke: "var(--muted-foreground)", fontSize: 11, tickLine: false, axisLine: false } as const;
  const line = { type: "monotone", strokeWidth: 2, dot: false, isAnimationActive: false, activeDot: { r: 4 } } as const;
  return (
    <ResponsiveContainer width="100%" height={height}>
      <LineChart data={points} margin={{ top: 8, right: 12, bottom: 0, left: 4 }}>
        <CartesianGrid vertical={false} stroke="var(--border)" />
        <XAxis dataKey="at" type="number" scale="time" domain={["dataMin", "dataMax"]} tickFormatter={(v) => time(Number(v), short)} minTickGap={56} {...axis} />
        <YAxis tickFormatter={(v) => bitrate(Number(v))} width={72} domain={[0, "auto"]} {...axis} />
        <Tooltip
          cursor={{ stroke: "var(--muted-foreground)" }}
          content={({ active, payload }) => {
            const p = active ? (payload?.[0]?.payload as TrafficPoint | undefined) : undefined;
            if (!p) return null;
            return (
              <div className="rounded-md border bg-popover px-3 py-2 text-xs shadow-lg">
                <p className="mb-1 text-muted-foreground">{time(p.at, true)}</p>
                <p className="flex items-center gap-2"><span className="h-0.5 w-3 bg-rx" />{t("traffic.down")}<b className="ml-auto pl-4 tabular-nums">{bitrate(p.rxBps)}</b></p>
                <p className="flex items-center gap-2"><span className="h-0.5 w-3 bg-tx" />{t("traffic.up")}<b className="ml-auto pl-4 tabular-nums">{bitrate(p.txBps)}</b></p>
              </div>
            );
          }}
        />
        <Line dataKey="rxBps" name={t("traffic.down")} stroke="var(--rx)" {...line} />
        <Line dataKey="txBps" name={t("traffic.up")} stroke="var(--tx)" {...line} />
      </LineChart>
    </ResponsiveContainer>
  );
}
