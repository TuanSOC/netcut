import { useEffect, useState } from "react";
import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { Panel } from "@/components/common";
import { Button } from "@/components/ui/button";
import { useT } from "@/i18n";
import { api } from "@/services/api";
import type { TimelinePoint } from "@/types";

const RANGES = ["24h", "7d", "30d"] as const;
type Range = (typeof RANGES)[number];

export function NetworkTimeline() {
  const { t, lang } = useT();
  const [range, setRange] = useState<Range>("24h");
  const [points, setPoints] = useState<TimelinePoint[]>([]);

  useEffect(() => {
    api.getNetworkTimeline(range).then(setPoints).catch(() => setPoints([]));
  }, [range]);

  const fmt = (ms: number) => {
    const loc = lang === "vi" ? "vi-VN" : "en-GB";
    if (range === "30d") return new Intl.DateTimeFormat(loc, { day: "2-digit", month: "short" }).format(ms);
    return new Intl.DateTimeFormat(loc, { hour: "2-digit", minute: "2-digit", ...(range === "7d" ? { weekday: "short" } : {}) }).format(ms);
  };

  return (
    <Panel
      title={t("timeline.title")}
      action={
        <div className="flex gap-1">
          {RANGES.map((r) => (
            <Button key={r} size="sm" variant={range === r ? "default" : "ghost"} className="h-6 px-2 text-xs" onClick={() => setRange(r)}>
              {t(`traffic.${r}`)}
            </Button>
          ))}
        </div>
      }
    >
      <div className="p-4">
        {points.length > 1 ? (
          <ResponsiveContainer width="100%" height={160}>
            <AreaChart data={points} margin={{ top: 8, right: 12, bottom: 0, left: 4 }}>
              <defs>
                <linearGradient id="timeline-fill" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--primary)" stopOpacity={0.3} />
                  <stop offset="100%" stopColor="var(--primary)" stopOpacity={0.05} />
                </linearGradient>
              </defs>
              <CartesianGrid vertical={false} stroke="var(--border)" />
              <XAxis dataKey="at" tickFormatter={fmt} stroke="var(--muted-foreground)" fontSize={11} tickLine={false} axisLine={false} />
              <YAxis allowDecimals={false} stroke="var(--muted-foreground)" fontSize={11} tickLine={false} axisLine={false} />
              <Tooltip
                labelFormatter={(v) => fmt(v as number)}
                formatter={(v) => [v as number, t("timeline.devicesOnline")]}
                contentStyle={{ background: "var(--card)", border: "1px solid var(--border)", borderRadius: 6, fontSize: 12 }}
              />
              <Area type="monotone" dataKey="count" stroke="var(--primary)" fill="url(#timeline-fill)" strokeWidth={2} dot={false} isAnimationActive={false} />
            </AreaChart>
          </ResponsiveContainer>
        ) : (
          <p className="py-10 text-center text-muted-foreground">{t("traffic.empty")}</p>
        )}
      </div>
    </Panel>
  );
}
