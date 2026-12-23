import { cn } from "cn";
import { Mono, SeverityTag } from "@/components/common";
import { Button } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { alertText, useT } from "@/i18n";
import { dateTime } from "@/lib/format";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import type { Alert } from "@/types";

export function AlertList({ alerts }: { alerts: Alert[] }) {
  const { t, lang } = useT();
  const { select, refreshAlerts } = useApp.getState();
  const devices = useApp((s) => s.devices);
  const { busy, run } = useAction();
  return (
    <ul className="divide-y">
      {alerts.map((a) => {
        const { title, detail } = alertText(t, a);
        return (
          <li key={a.id} className={cn("grid grid-cols-[8.5rem_1fr_auto] gap-4 px-4 py-3", a.acknowledged && "opacity-60")}>
            <SeverityTag severity={a.severity} />
            <div className="min-w-0 space-y-1">
              <p className="font-medium">{title}</p>
              <p className="text-muted-foreground">{detail}</p>
              <details className="text-xs text-muted-foreground">
                <summary className="w-fit cursor-pointer">{t("alerts.evidence")}</summary>
                <dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
                  {Object.entries(a.evidence).filter(([, v]) => v !== null).map(([k, v]) => (
                    <div key={k} className="contents"><dt>{k}</dt><dd className="break-all"><Mono>{Array.isArray(v) ? v.join(", ") : String(v)}</Mono></dd></div>
                  ))}
                </dl>
              </details>
            </div>
            <div className="flex flex-col items-end gap-1">
              <time className="text-xs whitespace-nowrap text-muted-foreground">{dateTime(a.at, lang)}</time>
              <div className="flex">
                {a.deviceId !== null && devices.some((d) => d.id === a.deviceId) &&
                  <Button variant="ghost" size="sm" onClick={() => select(a.deviceId)}>{t("alerts.openDevice")}</Button>}
                {!a.acknowledged &&
                  <Button variant="ghost" size="sm" disabled={busy} onClick={() => run(async () => { await api.acknowledgeAlerts(a.id); await refreshAlerts(); })}>{t("alerts.ack")}</Button>}
              </div>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
