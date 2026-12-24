import { useEffect, useState } from "react";
import { Panel } from "@/components/common";
import { api, on } from "@/services/api";
import { useT } from "@/i18n";
import { bytes } from "@/lib/format";
import { useApp } from "@/stores/app";
import type { TopTalker } from "@/types";

export function TopTalkers() {
  const { t } = useT();
  const select = useApp((s) => s.select);
  const [talkers, setTalkers] = useState<TopTalker[]>([]);

  const load = () => { api.getTopTalkers(24, 5).then(setTalkers).catch(() => {}); };
  useEffect(() => { load(); }, []);
  useEffect(() => {
    const p = on("device-traffic:updated", load);
    return () => { p.then((u) => u()); };
  }, []);

  if (talkers.length === 0) {
    return (
      <Panel title={t("traffic.topTalkers")}>
        <p className="p-4 text-muted-foreground">{t("traffic.noRouter")}</p>
      </Panel>
    );
  }

  const max = Math.max(...talkers.map((t) => t.totalRx + t.totalTx), 1);

  return (
    <Panel title={t("traffic.topTalkers")}>
      <ul className="divide-y">
        {talkers.map((tk) => {
          const total = tk.totalRx + tk.totalTx;
          return (
            <li key={tk.deviceId}>
              <button type="button" className="flex w-full items-center gap-3 px-4 py-2 text-left hover:bg-accent" onClick={() => select(tk.deviceId)}>
                <span className="min-w-0 flex-1 truncate">{tk.name ?? tk.ip}</span>
                <div className="flex w-32 gap-0.5">
                  <div className="h-2 rounded-l bg-sky-500" style={{ width: `${(tk.totalRx / max) * 100}%` }} />
                  <div className="h-2 rounded-r bg-emerald-500" style={{ width: `${(tk.totalTx / max) * 100}%` }} />
                </div>
                <span className="w-16 text-right font-mono text-xs">{bytes(total)}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}
